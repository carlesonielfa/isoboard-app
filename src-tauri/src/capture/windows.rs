//! Region capture through the Windows Snipping Tool overlay.
//!
//! `ms-screenclip:` opens the system region picker, which places the selected
//! image on the clipboard. The backend watches the clipboard sequence number
//! for a new image and treats the overlay leaving the foreground without one
//! as a cancelled selection.

use std::time::{Duration, Instant};

use windows::core::{w, PWSTR};
use windows::Win32::Foundation::{CloseHandle, HWND};
use windows::Win32::System::DataExchange::GetClipboardSequenceNumber;
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetWindowThreadProcessId, SW_SHOWNORMAL,
};

use super::CaptureBackend;
use super::{CaptureError, CaptureOutcome, CaptureRequest};

const POLL: Duration = Duration::from_millis(50);
/// How long the overlay may take to appear after the launch request.
const OVERLAY_START: Duration = Duration::from_secs(5);
/// How long the clipboard may lag behind the overlay closing.
const CLIPBOARD_GRACE: Duration = Duration::from_millis(1500);
/// Ends a selection that nobody finishes.
const SELECTION_LIMIT: Duration = Duration::from_secs(600);
/// Snipping Tool hosts its overlay in one of these processes, depending on the
/// Windows version.
const OVERLAY_PROCESSES: [&str; 2] = ["screenclippinghost.exe", "snippingtool.exe"];

pub(super) struct PlatformCaptureBackend;

impl CaptureBackend for PlatformCaptureBackend {
    fn capture(&self, request: CaptureRequest) -> Result<CaptureOutcome, CaptureError> {
        match request {
            CaptureRequest::Region => capture_region(),
        }
    }
}

fn capture_region() -> Result<CaptureOutcome, CaptureError> {
    let initial = clipboard_sequence();
    open_overlay()?;

    let started = Instant::now();
    let mut overlay_seen = false;
    let mut overlay_left: Option<Instant> = None;
    loop {
        if clipboard_sequence() != initial {
            if let Some(bytes) = read_clipboard_png()? {
                return Ok(CaptureOutcome { bytes });
            }
        }
        let overlay_active = foreground_is_overlay();
        if overlay_active {
            overlay_seen = true;
            overlay_left = None;
        } else if overlay_seen {
            let left = *overlay_left.get_or_insert_with(Instant::now);
            if left.elapsed() >= CLIPBOARD_GRACE {
                return Err(CaptureError::Cancelled);
            }
        } else if started.elapsed() >= OVERLAY_START {
            return Err(CaptureError::Io(
                "The Windows Snipping Tool did not open.".into(),
            ));
        }
        if started.elapsed() >= SELECTION_LIMIT {
            return Err(CaptureError::Cancelled);
        }
        std::thread::sleep(POLL);
    }
}

fn open_overlay() -> Result<(), CaptureError> {
    // SAFETY: The operation and URI are static NUL-terminated strings, and
    // the remaining arguments are null as ShellExecuteW permits.
    let result = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            w!("ms-screenclip:"),
            None,
            None,
            SW_SHOWNORMAL,
        )
    };
    // Values above 32 report success.
    if result.0 as usize > 32 {
        Ok(())
    } else {
        Err(CaptureError::Io(
            "Could not open the Windows Snipping Tool.".into(),
        ))
    }
}

fn clipboard_sequence() -> u32 {
    // SAFETY: The call has no arguments and only reads a counter.
    unsafe { GetClipboardSequenceNumber() }
}

/// Returns the clipboard image as PNG, or `None` when the clipboard changed to
/// something other than an image or is still being written.
fn read_clipboard_png() -> Result<Option<Vec<u8>>, CaptureError> {
    let Ok(mut clipboard) = arboard::Clipboard::new() else {
        return Ok(None);
    };
    let Ok(image) = clipboard.get_image() else {
        return Ok(None);
    };
    let buffer = image::RgbaImage::from_raw(
        image.width as u32,
        image.height as u32,
        image.bytes.into_owned(),
    )
    .ok_or_else(|| CaptureError::Io("The clipboard image is malformed.".into()))?;
    let mut bytes = Vec::new();
    buffer
        .write_to(
            &mut std::io::Cursor::new(&mut bytes),
            image::ImageFormat::Png,
        )
        .map_err(|error| CaptureError::Io(error.to_string()))?;
    Ok(Some(bytes))
}

fn foreground_is_overlay() -> bool {
    // SAFETY: GetForegroundWindow has no preconditions.
    let window = unsafe { GetForegroundWindow() };
    if window.is_invalid() {
        return false;
    }
    process_name(window).is_some_and(|name| OVERLAY_PROCESSES.contains(&name.as_str()))
}

fn process_name(window: HWND) -> Option<String> {
    let mut process_id = 0;
    // SAFETY: `window` is a window handle and `process_id` is a valid out
    // pointer for the duration of the call.
    unsafe { GetWindowThreadProcessId(window, Some(&mut process_id)) };
    if process_id == 0 {
        return None;
    }
    // SAFETY: The process handle is closed below. The path buffer and its
    // length stay valid for the duration of the query.
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process_id).ok()?;
        let mut buffer = [0u16; 1024];
        let mut length = buffer.len() as u32;
        let queried = QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_WIN32,
            PWSTR(buffer.as_mut_ptr()),
            &mut length,
        );
        let _ = CloseHandle(process);
        queried.ok()?;
        let path = String::from_utf16_lossy(&buffer[..length as usize]);
        path.rsplit('\\').next().map(str::to_ascii_lowercase)
    }
}
