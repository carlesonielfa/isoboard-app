use crate::application_config::APPLICATION;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tauri::image::Image;
use tauri::tray::TrayIcon;
use tauri::{Manager, Runtime};

use crate::capture::{CaptureSource, CaptureStatus};

const FRAME_BYTES: [&[u8]; 4] = [
    include_bytes!("../icons/tray-animation/frame-1.png"),
    include_bytes!("../icons/tray-animation/frame-2.png"),
    include_bytes!("../icons/tray-animation/frame-3.png"),
    include_bytes!("../icons/tray-animation/frame-4.png"),
];
const SELECTING_BYTES: &[u8] = include_bytes!("../icons/tray-animation/selecting.png");

/// The tray icon when nothing is happening: the white logo, which macOS tints
/// as a template image. Windows uses a tile for the window icon, so its tray
/// takes the logo from the bundled artwork instead.
pub(crate) fn idle_icon<R: Runtime>(app: &tauri::AppHandle<R>) -> Option<Image<'static>> {
    #[cfg(target_os = "windows")]
    {
        let _ = app;
        match decode_icon(include_bytes!("../icons/32x32.png")) {
            Ok(icon) => Some(tinted(icon)),
            Err(error) => {
                eprintln!("isoboard: could not load the tray icon: {error}");
                None
            }
        }
    }
    #[cfg(not(target_os = "windows"))]
    app.default_window_icon()
        .map(|icon| icon.clone().to_owned())
}

/// Windows draws tray icons as they are, so the white artwork turns black on a
/// light taskbar. Only the colour changes; the alpha keeps dimmed layers.
fn tinted(icon: Image<'static>) -> Image<'static> {
    #[cfg(target_os = "windows")]
    {
        let color = if crate::taskbar_theme::is_light() {
            0
        } else {
            255
        };
        let (width, height) = (icon.width(), icon.height());
        let mut rgba = icon.rgba().to_vec();
        for pixel in rgba.as_chunks_mut::<4>().0 {
            pixel[..3].fill(color);
        }
        Image::new_owned(rgba, width, height)
    }
    #[cfg(not(target_os = "windows"))]
    icon
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct ActivityState {
    generation: u64,
    sequence: Option<u64>,
    selecting: bool,
    frame: usize,
}

impl ActivityState {
    /// Marks a region selection as active. Returns false when the sequence is
    /// already shown.
    fn select(&mut self, sequence: u64) -> bool {
        if self.sequence == Some(sequence) {
            return false;
        }

        self.generation = self.generation.wrapping_add(1);
        self.sequence = Some(sequence);
        self.selecting = true;
        self.frame = 0;
        true
    }

    /// Starts processing, taking over from that sequence's selection icon.
    fn start(&mut self, sequence: u64, frame_count: usize) -> Option<(u64, usize)> {
        if self.sequence == Some(sequence) && !self.selecting {
            return None;
        }

        self.generation = self.generation.wrapping_add(1);
        self.sequence = Some(sequence);
        self.selecting = false;
        self.frame = 0;
        Some((self.generation, self.frame % frame_count.max(1)))
    }

    fn stop(&mut self, sequence: u64) -> bool {
        if self.sequence != Some(sequence) {
            return false;
        }

        self.generation = self.generation.wrapping_add(1);
        self.sequence = None;
        self.selecting = false;
        self.frame = 0;
        true
    }

    fn next_frame(&mut self, generation: u64, frame_count: usize) -> Option<usize> {
        if self.sequence.is_none()
            || self.selecting
            || self.generation != generation
            || frame_count == 0
        {
            return None;
        }

        self.frame = (self.frame + 1) % frame_count;
        Some(self.frame)
    }

    fn current_frame_duration(&self) -> Duration {
        let frames = &APPLICATION.feedback.tray_frame_milliseconds;
        Duration::from_millis(frames[self.frame % frames.len()])
    }
}

trait TrayActivityPresenter: Send + Sync {
    fn frame_count(&self) -> usize;
    /// Shows the idle icon, with the attention dot when something needs the user.
    fn show_idle(&self, attention: bool);
    fn show_selecting(&self);
    fn show_processing_frame(&self, frame: usize);
}

struct TauriTrayActivityPresenter<R: Runtime> {
    tray: TrayIcon<R>,
    idle: Option<Image<'static>>,
    idle_attention: Option<Image<'static>>,
    selecting: Image<'static>,
    processing_frames: Vec<Image<'static>>,
}

impl<R: Runtime> TauriTrayActivityPresenter<R> {
    fn show(&self, icon: Image<'static>, label: &str) {
        if let Err(error) = self
            .tray
            .set_icon_with_as_template(Some(tinted(icon)), cfg!(target_os = "macos"))
        {
            eprintln!("isoboard: could not update {label} tray icon: {error}");
        }
    }
}

/// Scale of the attention icon relative to the idle icon. macOS draws menu bar
/// icons 18 pt tall whatever their pixel size, so the larger image keeps the
/// same size and gives the dot a sharp edge on Retina displays.
const ATTENTION_SCALE: u32 = 4;

/// The idle icon with a dot in its top-right corner. A transparent ring keeps
/// the dot apart from the logo; macOS tints both as one template image.
fn with_attention_dot(icon: &Image<'_>) -> Image<'static> {
    let (width, height) = (
        icon.width() * ATTENTION_SCALE,
        icon.height() * ATTENTION_SCALE,
    );
    let logo = image::RgbaImage::from_raw(icon.width(), icon.height(), icon.rgba().to_vec())
        .map(|logo| {
            image::imageops::resize(
                &logo,
                width,
                height,
                image::imageops::FilterType::CatmullRom,
            )
        })
        .unwrap_or_else(|| image::RgbaImage::new(width, height));
    let mut rgba = logo.into_raw();
    let radius = width.min(height) as f32 * 0.14;
    let gap = radius * 0.5;
    let (center_x, center_y) = (width as f32 - radius, radius);
    for y in 0..height {
        for x in 0..width {
            let distance =
                ((x as f32 + 0.5 - center_x).powi(2) + (y as f32 + 0.5 - center_y).powi(2)).sqrt();
            // Coverage over a one-pixel band anti-aliases both edges.
            let dot = (radius + 0.5 - distance).clamp(0.0, 1.0);
            let logo_kept = (distance - radius - gap + 0.5).clamp(0.0, 1.0);
            let pixel = ((y * width + x) * 4) as usize;
            let alpha = (f32::from(rgba[pixel + 3]) * logo_kept).max(dot * 255.0);
            if dot > 0.0 {
                rgba[pixel..pixel + 3].copy_from_slice(&[0, 0, 0]);
            }
            rgba[pixel + 3] = alpha.round() as u8;
        }
    }
    Image::new_owned(rgba, width, height)
}

fn decode_icon(bytes: &[u8]) -> Result<Image<'static>, String> {
    let decoded = image::load_from_memory(bytes)
        .map_err(|error| format!("could not load tray icon: {error}"))?
        .into_rgba8();
    let width = decoded.width();
    let height = decoded.height();
    Ok(Image::new_owned(decoded.into_raw(), width, height))
}

impl<R: Runtime> TrayActivityPresenter for TauriTrayActivityPresenter<R> {
    fn frame_count(&self) -> usize {
        if cfg!(target_os = "macos") {
            self.processing_frames.len()
        } else {
            // Windows and Linux tray implementations do not have a portable
            // animated icon contract, so they retain a visible busy frame.
            usize::from(!self.processing_frames.is_empty())
        }
    }

    fn show_idle(&self, attention: bool) {
        let icon = if attention {
            self.idle_attention.clone()
        } else {
            self.idle.clone()
        };
        if let Some(icon) = icon {
            self.show(icon, "idle");
        }
    }

    fn show_selecting(&self) {
        self.show(self.selecting.clone(), "selecting");
    }

    fn show_processing_frame(&self, frame: usize) {
        if let Some(icon) = self.processing_frames.get(frame).cloned() {
            self.show(icon, "processing");
        }
    }
}

struct TrayActivityInner {
    state: Mutex<ActivityState>,
    attention: Mutex<bool>,
    render_lock: Mutex<()>,
    animation_task: Mutex<Option<tauri::async_runtime::JoinHandle<()>>>,
    presenter: Arc<dyn TrayActivityPresenter>,
}

#[derive(Clone)]
pub(crate) struct TrayActivityController {
    inner: Arc<TrayActivityInner>,
}

impl TrayActivityController {
    pub(crate) fn new<R: Runtime>(
        tray: TrayIcon<R>,
        idle: Option<Image<'static>>,
    ) -> Result<Self, String> {
        let processing_frames = FRAME_BYTES
            .iter()
            .map(|bytes| decode_icon(bytes))
            .collect::<Result<Vec<_>, _>>()?;
        let presenter = TauriTrayActivityPresenter {
            tray,
            idle_attention: idle.as_ref().map(with_attention_dot),
            idle,
            selecting: decode_icon(SELECTING_BYTES)?,
            processing_frames,
        };
        let controller = Self {
            inner: Arc::new(TrayActivityInner {
                state: Mutex::new(ActivityState::default()),
                attention: Mutex::new(false),
                render_lock: Mutex::new(()),
                animation_task: Mutex::new(None),
                presenter: Arc::new(presenter),
            }),
        };
        #[cfg(target_os = "windows")]
        {
            let redrawn = controller.clone();
            crate::taskbar_theme::watch(move || redrawn.redraw());
        }
        Ok(controller)
    }

    /// Shows the current icon again, so it picks up a new taskbar theme.
    #[cfg(target_os = "windows")]
    fn redraw(&self) {
        let _render_guard = self
            .inner
            .render_lock
            .lock()
            .expect("tray activity render lock poisoned");
        let state = *self
            .inner
            .state
            .lock()
            .expect("tray activity state lock poisoned");
        if state.sequence.is_none() {
            self.inner.presenter.show_idle(self.attention());
        } else if state.selecting {
            self.inner.presenter.show_selecting();
        } else {
            self.inner.presenter.show_processing_frame(state.frame);
        }
    }

    pub(crate) fn update<R: Runtime>(&self, _app: &tauri::AppHandle<R>, status: &CaptureStatus) {
        match status {
            CaptureStatus::LoadingModel { sequence, .. }
            | CaptureStatus::DownloadingModel { sequence, .. }
            | CaptureStatus::Processing { sequence, .. } => self.start_processing(*sequence),
            CaptureStatus::Completed { sequence, .. }
            | CaptureStatus::Cancelled { sequence, .. }
            | CaptureStatus::Failed { sequence, .. } => self.stop_processing(*sequence),
            // The bracketed icon confirms that this app's shortcut started the
            // region selection. It stays until processing or a terminal status.
            CaptureStatus::Started {
                sequence,
                source: CaptureSource::Region,
                ..
            } => self.start_selecting(*sequence),
            CaptureStatus::Idle { .. }
            | CaptureStatus::Started { .. }
            | CaptureStatus::ImageReady { .. } => {}
        }
    }

    fn start_selecting(&self, sequence: u64) {
        let _render_guard = self
            .inner
            .render_lock
            .lock()
            .expect("tray activity render lock poisoned");
        let selecting = self
            .inner
            .state
            .lock()
            .expect("tray activity state lock poisoned")
            .select(sequence);
        if selecting {
            self.cancel_animation_task();
            self.inner.presenter.show_selecting();
        }
    }

    fn start_processing(&self, sequence: u64) {
        let _render_guard = self
            .inner
            .render_lock
            .lock()
            .expect("tray activity render lock poisoned");
        let frame_count = self.inner.presenter.frame_count();
        let Some((generation, frame)) = self
            .inner
            .state
            .lock()
            .expect("tray activity state lock poisoned")
            .start(sequence, frame_count)
        else {
            return;
        };
        self.inner.presenter.show_processing_frame(frame);

        if frame_count <= 1 {
            self.cancel_animation_task();
            return;
        }

        let inner = Arc::clone(&self.inner);
        let task = tauri::async_runtime::spawn(async move {
            loop {
                let frame_duration = inner
                    .state
                    .lock()
                    .expect("tray activity state lock poisoned")
                    .current_frame_duration();
                tokio::time::sleep(frame_duration).await;
                let _render_guard = inner
                    .render_lock
                    .lock()
                    .expect("tray activity render lock poisoned");
                let frame = inner
                    .state
                    .lock()
                    .expect("tray activity state lock poisoned")
                    .next_frame(generation, inner.presenter.frame_count());
                let Some(frame) = frame else {
                    break;
                };
                inner.presenter.show_processing_frame(frame);
            }
        });
        if let Some(previous) = self
            .inner
            .animation_task
            .lock()
            .expect("tray activity task lock poisoned")
            .replace(task)
        {
            previous.abort();
        }
    }

    fn stop_processing(&self, sequence: u64) {
        let _render_guard = self
            .inner
            .render_lock
            .lock()
            .expect("tray activity render lock poisoned");
        let stopped = self
            .inner
            .state
            .lock()
            .expect("tray activity state lock poisoned")
            .stop(sequence);
        if stopped {
            self.inner.presenter.show_idle(self.attention());
            self.cancel_animation_task();
        }
    }

    fn attention(&self) -> bool {
        *self
            .inner
            .attention
            .lock()
            .expect("tray attention lock poisoned")
    }

    /// Mark the idle icon as needing the user. A capture in progress keeps its
    /// own icon and shows the change when it ends.
    fn set_attention(&self, attention: bool) {
        let _render_guard = self
            .inner
            .render_lock
            .lock()
            .expect("tray activity render lock poisoned");
        let changed = std::mem::replace(
            &mut *self
                .inner
                .attention
                .lock()
                .expect("tray attention lock poisoned"),
            attention,
        ) != attention;
        let idle = self
            .inner
            .state
            .lock()
            .expect("tray activity state lock poisoned")
            .sequence
            .is_none();
        if changed && idle {
            self.inner.presenter.show_idle(attention);
        }
    }

    fn cancel_animation_task(&self) {
        if let Some(task) = self
            .inner
            .animation_task
            .lock()
            .expect("tray activity task lock poisoned")
            .take()
        {
            task.abort();
        }
    }
}

/// Show or clear the attention dot on the menu bar icon.
pub(crate) fn set_attention<R: Runtime>(app: &tauri::AppHandle<R>, attention: bool) {
    if let Some(controller) = app.try_state::<TrayActivityController>() {
        controller.set_attention(attention);
    }
}

pub(crate) fn update<R: Runtime>(app: &tauri::AppHandle<R>, status: &CaptureStatus) {
    if let Some(controller) = app.try_state::<TrayActivityController>() {
        controller.update(app, status);
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::{with_attention_dot, ActivityState, ATTENTION_SCALE};

    #[test]
    fn duplicate_processing_status_does_not_restart_generation() {
        let mut state = ActivityState::default();

        assert_eq!(state.start(7, 3), Some((1, 0)));
        assert_eq!(state.start(7, 3), None);
        assert_eq!(state.next_frame(1, 3), Some(1));
    }

    #[test]
    fn stopping_invalidates_old_timer_generation_and_restores_idle_state() {
        let mut state = ActivityState::default();

        let (generation, _) = state.start(11, 3).expect("first processing status starts");
        assert!(state.stop(11));
        assert!(!state.stop(11));
        assert_eq!(state.next_frame(generation, 3), None);
    }

    #[test]
    fn terminal_status_for_an_older_sequence_does_not_stop_current_processing() {
        let mut state = ActivityState::default();

        let (generation, _) = state.start(11, 3).expect("first processing status starts");
        assert_eq!(state.start(12, 3), Some((2, 0)));
        assert!(!state.stop(11));
        assert_eq!(state.next_frame(generation, 3), None);
        assert_eq!(state.next_frame(2, 3), Some(1));
    }

    #[test]
    fn region_selection_hands_off_to_processing_and_cancel_restores_idle() {
        let mut state = ActivityState::default();

        assert!(state.select(5));
        assert!(!state.select(5));
        assert_eq!(state.next_frame(1, 4), None);
        assert_eq!(state.start(5, 4), Some((2, 0)));
        assert_eq!(state.next_frame(2, 4), Some(1));

        assert!(state.select(6));
        assert!(state.stop(6));
        assert!(state.sequence.is_none() && !state.selecting);
    }

    #[test]
    fn frame_duration_holds_full_logo_longer_than_moving_frames() {
        let mut state = ActivityState::default();

        assert_eq!(state.start(21, 4), Some((1, 0)));
        assert_eq!(state.current_frame_duration(), Duration::from_millis(300));
        assert_eq!(state.next_frame(1, 4), Some(1));
        assert_eq!(state.current_frame_duration(), Duration::from_millis(300));
        assert_eq!(state.next_frame(1, 4), Some(2));
        assert_eq!(state.current_frame_duration(), Duration::from_millis(300));
        assert_eq!(state.next_frame(1, 4), Some(3));
        assert_eq!(state.current_frame_duration(), Duration::from_millis(500));
        assert_eq!(state.next_frame(1, 4), Some(0));
        assert_eq!(state.current_frame_duration(), Duration::from_millis(300));
    }

    #[test]
    fn attention_dot_sits_in_the_top_right_corner_inside_a_clear_ring() {
        let icon = tauri::image::Image::new_owned(vec![200; 20 * 20 * 4], 20, 20);
        let badged = with_attention_dot(&icon);
        let size = 20 * ATTENTION_SCALE;
        assert_eq!((badged.width(), badged.height()), (size, size));
        let pixel = |x: u32, y: u32| &badged.rgba()[((y * size + x) * 4) as usize..][..4];
        // The dot (radius 11.2 px at this size), the ring between dot and logo,
        // and the untouched logo.
        assert_eq!(pixel(size - 11, 11), &[0, 0, 0, 255]);
        assert_eq!(pixel(size - 11, 11 + 14)[3], 0);
        assert_eq!(pixel(10, size - 10), &[200, 200, 200, 200]);
        // The dot's edge blends instead of stepping.
        let edge = (11..40).map(|y| pixel(size - 11, y)[3]);
        assert!(edge.into_iter().any(|alpha| alpha > 0 && alpha < 255));
    }
}
