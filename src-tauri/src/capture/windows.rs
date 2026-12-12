//! Region capture with isoboard's own picker.
//!
//! The backend copies every display into one still image, then covers the
//! virtual screen with a borderless window that shows that image dimmed. The
//! user drags a rectangle, and the selection is cropped from the still image
//! at full resolution. Esc, a right click or switching away cancels. Nothing
//! is written to the clipboard or to disk.

use std::cell::RefCell;
use std::sync::OnceLock;
use std::time::Duration;

use windows::core::{w, BOOL, PCWSTR};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DwmFlush, DwmSetWindowAttribute, DWMWA_TRANSITIONS_FORCEDISABLED,
};
use windows::Win32::Graphics::Gdi::{
    AlphaBlend, BeginPaint, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreateDIBSection,
    DeleteDC, DeleteObject, EndPaint, FrameRect, GdiFlush, GetDC, GetStockObject, InvalidateRect,
    ReleaseDC, SelectObject, UpdateWindow, AC_SRC_OVER, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
    BLENDFUNCTION, CAPTUREBLT, DIB_RGB_COLORS, HBITMAP, HBRUSH, HDC, HGDIOBJ, PAINTSTRUCT,
    ROP_CODE, SRCCOPY, WHITE_BRUSH,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{
    SetThreadDpiAwarenessContext, DPI_AWARENESS_CONTEXT, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, VK_ESCAPE};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetForegroundWindow,
    GetMessageW, GetSystemMetrics, LoadCursorW, RegisterClassExW, SetForegroundWindow, SetTimer,
    ShowWindow, TranslateMessage, IDC_CROSS, MSG, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN,
    SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SW_SHOW, WA_INACTIVE, WM_ACTIVATE, WM_CLOSE,
    WM_DISPLAYCHANGE, WM_DPICHANGED, WM_ERASEBKGND, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP,
    WM_MOUSEMOVE, WM_PAINT, WM_RBUTTONDOWN, WM_TIMER, WNDCLASSEXW, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
    WS_POPUP,
};

use super::CaptureBackend;
use super::{CaptureError, CaptureOutcome, CaptureRequest};

const CLASS_NAME: PCWSTR = w!("isoboard.RegionPicker");
/// Ends a selection that nobody finishes.
const SELECTION_LIMIT: Duration = Duration::from_secs(600);
/// A drag smaller than this in either direction counts as a stray click.
const MIN_SELECTION: i32 = 4;
/// How dark the area outside the selection is, out of 255.
const SHADE_ALPHA: u8 = 128;

pub(super) struct PlatformCaptureBackend;

impl CaptureBackend for PlatformCaptureBackend {
    fn capture(&self, request: CaptureRequest) -> Result<CaptureOutcome, CaptureError> {
        match request {
            CaptureRequest::Region => capture_region(),
        }
    }
}

fn capture_region() -> Result<CaptureOutcome, CaptureError> {
    // Screen coordinates in physical pixels on every display.
    let _dpi = PerMonitorDpi::enter();
    // Lets windows hidden as the capture started, such as the status overlay,
    // leave the screen before it is copied.
    // SAFETY: DwmFlush has no preconditions.
    let _ = unsafe { DwmFlush() };

    let (origin, screenshot) = take_screenshot()?;
    let (screenshot, selection) = pick(screenshot, origin)?;
    let Some(area) = selection else {
        return Err(CaptureError::Cancelled);
    };

    let rgba = crop_rgba(screenshot.pixels(), screenshot.width as usize, area);
    let image = image::RgbaImage::from_raw(area.width() as u32, area.height() as u32, rgba)
        .ok_or_else(|| CaptureError::Io("The selected area is malformed.".into()))?;
    let mut bytes = Vec::new();
    image
        .write_to(
            &mut std::io::Cursor::new(&mut bytes),
            image::ImageFormat::Png,
        )
        .map_err(|error| CaptureError::Io(error.to_string()))?;
    Ok(CaptureOutcome { bytes })
}

/// Copies the whole virtual screen. Returns its top-left corner in screen
/// coordinates, which can be negative, and the image.
fn take_screenshot() -> Result<((i32, i32), Dib), CaptureError> {
    // SAFETY: GetSystemMetrics has no preconditions.
    let (x, y, width, height) = unsafe {
        (
            GetSystemMetrics(SM_XVIRTUALSCREEN),
            GetSystemMetrics(SM_YVIRTUALSCREEN),
            GetSystemMetrics(SM_CXVIRTUALSCREEN),
            GetSystemMetrics(SM_CYVIRTUALSCREEN),
        )
    };
    let screenshot = Dib::new(width, height)?;
    // SAFETY: The screen DC is released below. The DIB DC covers `width` by
    // `height` pixels, so the copy stays inside it.
    unsafe {
        let screen = GetDC(None);
        if screen.is_invalid() {
            return Err(screen_error());
        }
        let copied = BitBlt(
            screenshot.dc,
            0,
            0,
            width,
            height,
            Some(screen),
            x,
            y,
            ROP_CODE(SRCCOPY.0 | CAPTUREBLT.0),
        );
        ReleaseDC(None, screen);
        copied.map_err(|_| screen_error())?;
        // The pixels are read through memory, so pending drawing must finish.
        let _ = GdiFlush();
    }
    Ok(((x, y), screenshot))
}

fn screen_error() -> CaptureError {
    CaptureError::Io("Could not copy the screen.".into())
}

struct Picker {
    screenshot: Dib,
    /// One black pixel, stretched over the area outside the selection.
    shade: Dib,
    anchor: Option<(i32, i32)>,
    selection: Option<Rect>,
    /// Set once the picker is done: the selected area, or `None` when it was
    /// cancelled.
    outcome: Option<Option<Rect>>,
}

thread_local! {
    /// The open picker. Each capture thread opens at most one.
    static PICKER: RefCell<Option<Picker>> = const { RefCell::new(None) };
}

/// Shows the picker over the screenshot until the user selects an area or
/// cancels, and hands the screenshot back.
fn pick(screenshot: Dib, origin: (i32, i32)) -> Result<(Dib, Option<Rect>), CaptureError> {
    register_window_class()?;
    let (width, height) = (screenshot.width, screenshot.height);
    let shade = Dib::new(1, 1)?;
    PICKER.set(Some(Picker {
        screenshot,
        shade,
        anchor: None,
        selection: None,
        outcome: None,
    }));

    // SAFETY: The window class is registered and its procedure only reads the
    // picker through PICKER. The window is destroyed before the picker is
    // taken back.
    let outcome = unsafe {
        let previous = GetForegroundWindow();
        let window = match CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            CLASS_NAME,
            w!("Select an area to capture"),
            WS_POPUP,
            origin.0,
            origin.1,
            width,
            height,
            None,
            None,
            Some(module_instance()),
            None,
        ) {
            Ok(window) => window,
            Err(error) => {
                PICKER.take();
                return Err(CaptureError::Io(format!(
                    "Could not open the capture picker: {error}"
                )));
            }
        };
        // Appear at once, without the fade that would show the live screen.
        let disabled = BOOL::from(true);
        let _ = DwmSetWindowAttribute(
            window,
            DWMWA_TRANSITIONS_FORCEDISABLED,
            (&raw const disabled).cast(),
            std::mem::size_of::<BOOL>() as u32,
        );
        let _ = ShowWindow(window, SW_SHOW);
        let _ = UpdateWindow(window);
        // Keyboard focus is needed for Esc. A right click cancels without it.
        let _ = SetForegroundWindow(window);
        SetTimer(Some(window), 1, SELECTION_LIMIT.as_millis() as u32, None);

        let mut message = MSG::default();
        let outcome = loop {
            if let Some(outcome) = PICKER.with_borrow(|picker| picker.as_ref()?.outcome) {
                break outcome;
            }
            if GetMessageW(&mut message, None, 0, 0).0 <= 0 {
                break None;
            }
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        };
        let _ = DestroyWindow(window);
        // Return focus to the app the user was in, where the result is pasted.
        if !previous.is_invalid() {
            let _ = SetForegroundWindow(previous);
        }
        outcome
    };

    let picker = PICKER
        .take()
        .ok_or_else(|| CaptureError::Io("The capture picker closed unexpectedly.".into()))?;
    Ok((picker.screenshot, outcome))
}

fn register_window_class() -> Result<(), CaptureError> {
    static REGISTERED: OnceLock<bool> = OnceLock::new();
    let registered = *REGISTERED.get_or_init(|| {
        // SAFETY: The class structure outlives the call, and its name and
        // procedure are static.
        unsafe {
            let class = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(window_procedure),
                hInstance: module_instance(),
                hCursor: LoadCursorW(None, IDC_CROSS).unwrap_or_default(),
                lpszClassName: CLASS_NAME,
                ..Default::default()
            };
            RegisterClassExW(&class) != 0
        }
    });
    if registered {
        Ok(())
    } else {
        Err(CaptureError::Io(
            "Could not register the capture picker.".into(),
        ))
    }
}

fn module_instance() -> HINSTANCE {
    // SAFETY: A null module name returns this executable's handle.
    unsafe { GetModuleHandleW(None) }
        .map(|module| HINSTANCE(module.0))
        .unwrap_or_default()
}

unsafe extern "system" fn window_procedure(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        // The paint handler covers every pixel.
        WM_ERASEBKGND => return LRESULT(1),
        WM_PAINT => {
            paint(window);
            return LRESULT(0);
        }
        WM_LBUTTONDOWN => {
            let point = pointer(lparam);
            let changed = with_picker(|picker| {
                picker.anchor = Some(point);
                let previous = picker.selection.take();
                picker.selection = Some(picker.selection_to(point));
                [previous, picker.selection]
            });
            invalidate(window, changed);
            // Keeps the drag when the pointer leaves the window's edge.
            // SAFETY: `window` belongs to this thread.
            unsafe { SetCapture(window) };
            return LRESULT(0);
        }
        WM_MOUSEMOVE => {
            let point = pointer(lparam);
            let changed = with_picker(|picker| {
                picker.anchor?;
                let previous = picker.selection;
                picker.selection = Some(picker.selection_to(point));
                Some([previous, picker.selection])
            })
            .flatten();
            invalidate(window, changed);
            return LRESULT(0);
        }
        WM_LBUTTONUP => {
            let point = pointer(lparam);
            let stray = with_picker(|picker| {
                picker.anchor?;
                let selection = picker.selection_to(point);
                if selection.width() >= MIN_SELECTION && selection.height() >= MIN_SELECTION {
                    picker.outcome = Some(Some(selection));
                    None
                } else {
                    picker.anchor = None;
                    Some([picker.selection.take(), None])
                }
            })
            .flatten();
            if stray.is_some() {
                invalidate(window, stray);
                // SAFETY: ReleaseCapture has no preconditions.
                let _ = unsafe { ReleaseCapture() };
            }
            return LRESULT(0);
        }
        WM_KEYDOWN if wparam.0 == usize::from(VK_ESCAPE.0) => {
            cancel();
            return LRESULT(0);
        }
        WM_ACTIVATE if (wparam.0 & 0xFFFF) as u32 == WA_INACTIVE => cancel(),
        WM_RBUTTONDOWN | WM_TIMER | WM_CLOSE | WM_DISPLAYCHANGE => {
            cancel();
            return LRESULT(0);
        }
        // Keeps covering every display at its original size.
        WM_DPICHANGED => return LRESULT(0),
        _ => {}
    }
    // SAFETY: Forwards the procedure's own arguments.
    unsafe { DefWindowProcW(window, message, wparam, lparam) }
}

impl Picker {
    fn selection_to(&self, pointer: (i32, i32)) -> Rect {
        let anchor = self.anchor.unwrap_or(pointer);
        selection(
            anchor,
            pointer,
            self.screenshot.width,
            self.screenshot.height,
        )
    }
}

/// Runs `action` on the open picker. Returns `None` while a message arrives
/// inside another handler, rather than panicking across the window procedure.
fn with_picker<T>(action: impl FnOnce(&mut Picker) -> T) -> Option<T> {
    PICKER.with(|cell| cell.try_borrow_mut().ok()?.as_mut().map(action))
}

fn cancel() {
    with_picker(|picker| {
        picker.outcome.get_or_insert(None);
    });
}

/// The pointer position in client coordinates, which match the screenshot.
fn pointer(lparam: LPARAM) -> (i32, i32) {
    let x = (lparam.0 & 0xFFFF) as u16 as i16;
    let y = ((lparam.0 >> 16) & 0xFFFF) as u16 as i16;
    (i32::from(x), i32::from(y))
}

fn invalidate(window: HWND, areas: Option<[Option<Rect>; 2]>) {
    for area in areas.into_iter().flatten().flatten() {
        let area = area.to_win32();
        // SAFETY: `window` belongs to this thread and `area` outlives the call.
        let _ = unsafe { InvalidateRect(Some(window), Some(&raw const area), false) };
    }
}

fn paint(window: HWND) {
    let mut paint = PAINTSTRUCT::default();
    // SAFETY: BeginPaint and EndPaint are paired on this window's thread.
    unsafe {
        let target = BeginPaint(window, &mut paint);
        PICKER.with(|cell| {
            if let Ok(picker) = cell.try_borrow() {
                if let Some(picker) = picker.as_ref() {
                    draw(picker, target, Rect::from(paint.rcPaint));
                }
            }
        });
        let _ = EndPaint(window, &paint);
    }
}

/// Draws `area` of the picker into `target` through an off-screen buffer, so
/// the selection does not flicker while it moves.
fn draw(picker: &Picker, target: HDC, area: Rect) {
    if area.is_empty() {
        return;
    }
    let (width, height) = (area.width(), area.height());
    // SAFETY: Every object created here is deselected and deleted before
    // returning. All copies stay inside the buffer and the screenshot.
    unsafe {
        let buffer = CreateCompatibleDC(Some(target));
        let bitmap = CreateCompatibleBitmap(target, width, height);
        if buffer.is_invalid() || bitmap.is_invalid() {
            let _ = DeleteObject(bitmap.into());
            let _ = DeleteDC(buffer);
            return;
        }
        let previous = SelectObject(buffer, bitmap.into());
        let _ = BitBlt(
            buffer,
            0,
            0,
            width,
            height,
            Some(picker.screenshot.dc),
            area.left,
            area.top,
            SRCCOPY,
        );
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: SHADE_ALPHA,
            AlphaFormat: 0,
        };
        let screen_width = picker.screenshot.width;
        let screen_height = picker.screenshot.height;
        for band in shaded(picker.selection, screen_width, screen_height) {
            let Some(part) = band.intersect(area) else {
                continue;
            };
            let _ = AlphaBlend(
                buffer,
                part.left - area.left,
                part.top - area.top,
                part.width(),
                part.height(),
                picker.shade.dc,
                0,
                0,
                1,
                1,
                blend,
            );
        }
        if let Some(selection) = picker.selection {
            let frame = selection.offset(-area.left, -area.top).to_win32();
            FrameRect(buffer, &frame, HBRUSH(GetStockObject(WHITE_BRUSH).0));
        }
        let _ = BitBlt(
            target,
            area.left,
            area.top,
            width,
            height,
            Some(buffer),
            0,
            0,
            SRCCOPY,
        );
        SelectObject(buffer, previous);
        let _ = DeleteObject(bitmap.into());
        let _ = DeleteDC(buffer);
    }
}

/// A 32-bit, top-down device-independent bitmap selected into its own memory
/// device context.
struct Dib {
    dc: HDC,
    bitmap: HBITMAP,
    previous: HGDIOBJ,
    bits: *const u8,
    width: i32,
    height: i32,
}

impl Dib {
    fn new(width: i32, height: i32) -> Result<Self, CaptureError> {
        if width <= 0 || height <= 0 {
            return Err(screen_error());
        }
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                // Negative for rows from the top down.
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        // SAFETY: `info` and `bits` outlive the calls. The bitmap is deleted
        // if the device context cannot be created, and otherwise by Drop.
        unsafe {
            let bitmap = CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0)
                .map_err(|_| screen_error())?;
            let dc = CreateCompatibleDC(None);
            if dc.is_invalid() || bits.is_null() {
                let _ = DeleteObject(bitmap.into());
                let _ = DeleteDC(dc);
                return Err(screen_error());
            }
            let previous = SelectObject(dc, bitmap.into());
            Ok(Self {
                dc,
                bitmap,
                previous,
                bits: bits.cast_const().cast(),
                width,
                height,
            })
        }
    }

    /// The pixels as blue, green, red and an unused byte, row by row.
    fn pixels(&self) -> &[u8] {
        let length = self.width as usize * self.height as usize * 4;
        // SAFETY: The DIB section holds `width` by `height` 32-bit pixels and
        // lives as long as `self`.
        unsafe { std::slice::from_raw_parts(self.bits, length) }
    }
}

impl Drop for Dib {
    fn drop(&mut self) {
        // SAFETY: The objects were created in `new` and are released once.
        unsafe {
            SelectObject(self.dc, self.previous);
            let _ = DeleteObject(self.bitmap.into());
            let _ = DeleteDC(self.dc);
        }
    }
}

/// Sets the calling thread to per-monitor DPI awareness until dropped.
struct PerMonitorDpi(DPI_AWARENESS_CONTEXT);

impl PerMonitorDpi {
    fn enter() -> Self {
        // SAFETY: The context is a predefined value.
        Self(unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) })
    }
}

impl Drop for PerMonitorDpi {
    fn drop(&mut self) {
        if !self.0 .0.is_null() {
            // SAFETY: Restores the context the thread had before.
            unsafe { SetThreadDpiAwarenessContext(self.0) };
        }
    }
}

/// A rectangle of pixels, with exclusive right and bottom edges.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Rect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

impl Rect {
    fn width(self) -> i32 {
        self.right - self.left
    }

    fn height(self) -> i32 {
        self.bottom - self.top
    }

    fn is_empty(self) -> bool {
        self.width() <= 0 || self.height() <= 0
    }

    fn intersect(self, other: Rect) -> Option<Rect> {
        let overlap = Rect {
            left: self.left.max(other.left),
            top: self.top.max(other.top),
            right: self.right.min(other.right),
            bottom: self.bottom.min(other.bottom),
        };
        (!overlap.is_empty()).then_some(overlap)
    }

    fn offset(self, x: i32, y: i32) -> Rect {
        Rect {
            left: self.left + x,
            top: self.top + y,
            right: self.right + x,
            bottom: self.bottom + y,
        }
    }

    fn to_win32(self) -> RECT {
        RECT {
            left: self.left,
            top: self.top,
            right: self.right,
            bottom: self.bottom,
        }
    }
}

impl From<RECT> for Rect {
    fn from(rect: RECT) -> Self {
        Rect {
            left: rect.left,
            top: rect.top,
            right: rect.right,
            bottom: rect.bottom,
        }
    }
}

/// The area between the drag start and the pointer, including the pixels under
/// both, kept inside a `width` by `height` screen.
fn selection(anchor: (i32, i32), pointer: (i32, i32), width: i32, height: i32) -> Rect {
    let x = |value: i32| value.clamp(0, width - 1);
    let y = |value: i32| value.clamp(0, height - 1);
    let (anchor_x, pointer_x) = (x(anchor.0), x(pointer.0));
    let (anchor_y, pointer_y) = (y(anchor.1), y(pointer.1));
    Rect {
        left: anchor_x.min(pointer_x),
        top: anchor_y.min(pointer_y),
        right: anchor_x.max(pointer_x) + 1,
        bottom: anchor_y.max(pointer_y) + 1,
    }
}

/// The parts of the screen outside the selection, which the picker dims.
fn shaded(selection: Option<Rect>, width: i32, height: i32) -> Vec<Rect> {
    let Some(selection) = selection else {
        return vec![Rect {
            left: 0,
            top: 0,
            right: width,
            bottom: height,
        }];
    };
    [
        Rect {
            left: 0,
            top: 0,
            right: width,
            bottom: selection.top,
        },
        Rect {
            left: 0,
            top: selection.bottom,
            right: width,
            bottom: height,
        },
        Rect {
            left: 0,
            top: selection.top,
            right: selection.left,
            bottom: selection.bottom,
        },
        Rect {
            left: selection.right,
            top: selection.top,
            right: width,
            bottom: selection.bottom,
        },
    ]
    .into_iter()
    .filter(|band| !band.is_empty())
    .collect()
}

/// Copies `area` of a top-down image of blue, green, red and unused bytes into
/// opaque RGBA.
fn crop_rgba(pixels: &[u8], width: usize, area: Rect) -> Vec<u8> {
    let row_length = area.width() as usize * 4;
    let mut rgba = Vec::with_capacity(row_length * area.height() as usize);
    for y in area.top as usize..area.bottom as usize {
        let start = (y * width + area.left as usize) * 4;
        for &[blue, green, red, _] in pixels[start..start + row_length].as_chunks::<4>().0 {
            rgba.extend_from_slice(&[red, green, blue, u8::MAX]);
        }
    }
    rgba
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selection_includes_both_corners_in_any_drag_direction_and_stays_on_screen() {
        let expected = Rect {
            left: 10,
            top: 20,
            right: 31,
            bottom: 41,
        };
        assert_eq!(selection((10, 20), (30, 40), 100, 100), expected);
        assert_eq!(selection((30, 40), (10, 20), 100, 100), expected);
        // A captured pointer reports positions past the window's edges.
        assert_eq!(
            selection((50, 50), (-20, 300), 100, 80),
            Rect {
                left: 0,
                top: 50,
                right: 51,
                bottom: 80,
            }
        );
    }

    #[test]
    fn shading_covers_exactly_the_screen_outside_the_selection() {
        let (width, height) = (40, 30);
        let inside = Rect {
            left: 5,
            top: 0,
            right: 12,
            bottom: 9,
        };
        let bands = shaded(Some(inside), width, height);
        for y in 0..height {
            for x in 0..width {
                let pixel = Rect {
                    left: x,
                    top: y,
                    right: x + 1,
                    bottom: y + 1,
                };
                let covering = bands
                    .iter()
                    .filter(|band| band.intersect(pixel).is_some())
                    .count();
                let expected = usize::from(inside.intersect(pixel).is_none());
                assert_eq!(covering, expected, "pixel ({x}, {y})");
            }
        }
    }

    #[test]
    fn crop_converts_the_selected_pixels_to_opaque_rgba() {
        // A 3 by 2 image where each pixel stores its index in blue and green.
        let pixels: Vec<u8> = (0u8..6).flat_map(|index| [index, index, 200, 0]).collect();
        let area = Rect {
            left: 1,
            top: 0,
            right: 3,
            bottom: 2,
        };
        assert_eq!(
            crop_rgba(&pixels, 3, area),
            [
                [200, 1, 1, 255],
                [200, 2, 2, 255],
                [200, 4, 4, 255],
                [200, 5, 5, 255],
            ]
            .concat()
        );
    }
}
