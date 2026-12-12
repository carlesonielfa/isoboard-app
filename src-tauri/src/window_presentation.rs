use serde::Serialize;
use tauri::{AppHandle, Manager, Runtime};

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "windows")]
mod windows;

pub(crate) fn cursor_over_window<R: Runtime>(
    window: &tauri::WebviewWindow<R>,
) -> Result<bool, String> {
    #[cfg(target_os = "macos")]
    {
        macos::cursor_over_window(window)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let cursor = window
            .app_handle()
            .cursor_position()
            .map_err(|error| error.to_string())?;
        let origin = window.outer_position().map_err(|error| error.to_string())?;
        let size = window.outer_size().map_err(|error| error.to_string())?;
        let left = f64::from(origin.x);
        let top = f64::from(origin.y);
        Ok(cursor.x >= left
            && cursor.x < left + f64::from(size.width)
            && cursor.y >= top
            && cursor.y < top + f64::from(size.height))
    }
}

pub(crate) fn set_overlay_opacity<R: Runtime>(
    window: &tauri::WebviewWindow<R>,
    opacity: f64,
    duration: std::time::Duration,
) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        macos::set_opacity(window, opacity, duration)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (window, opacity, duration);
        Ok(())
    }
}

/// Lets the overlay content define the window shape.
///
/// Windows draws its own frame, border, and corner radius around an
/// undecorated window that has a shadow, which would enclose the overlay.
pub(crate) fn prepare_overlay_window<R: Runtime>(window: &tauri::WebviewWindow<R>) {
    #[cfg(target_os = "windows")]
    if let Err(error) = window.set_shadow(false) {
        eprintln!("isoboard: could not remove the capture overlay frame: {error}");
    }
    #[cfg(not(target_os = "windows"))]
    let _ = window;
}

/// Removes the native Windows title bar so the app draws the window controls.
///
/// Where Windows 11 draws acrylic, the main window keeps its system frame,
/// which also gives it rounded corners, a border and a shadow. Elsewhere the
/// frame only rounds corners to 8 px and draws its own border, so the window
/// drops it and the app shell rounds itself like macOS.
pub(crate) fn prepare_main_window<R: Runtime>(app: &AppHandle<R>) {
    #[cfg(target_os = "windows")]
    if let Some(window) = app.get_webview_window("main") {
        if let Err(error) = window.set_decorations(false) {
            eprintln!("isoboard: could not remove the main window title bar: {error}");
        }
        if windows::acrylic_supported() {
            if let Err(error) = windows::apply_acrylic(&window) {
                eprintln!("isoboard: could not apply the main window backdrop: {error}");
            }
        } else if let Err(error) = window.set_shadow(false) {
            eprintln!("isoboard: could not remove the main window frame: {error}");
        }
    }
    #[cfg(not(target_os = "windows"))]
    let _ = app;
}

#[derive(Clone, Copy, Debug, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PresentationCapabilities {
    pub(crate) native_backdrop: bool,
    /// The webview draws classic always-visible scrollbars, so the app styles
    /// its own instead of relying on system overlay scrollbars.
    pub(crate) custom_scrollbars: bool,
    /// The window has no native title bar, so the app header draws the
    /// minimize, maximize, and close buttons.
    pub(crate) custom_window_controls: bool,
    /// The window has no system frame, so the app shell draws the rounded
    /// corners and border, except while the window is maximized.
    pub(crate) custom_window_shape: bool,
    pub(crate) shortcut_presentation_platform: ShortcutPresentationPlatform,
}

#[derive(Clone, Copy, Debug, Serialize, specta::Type)]
#[serde(rename_all = "lowercase")]
// Every variant exists on every platform so the generated bindings do not
// depend on the build host.
#[allow(dead_code)]
pub(crate) enum ShortcutPresentationPlatform {
    Macos,
    Windows,
    Linux,
    Generic,
}

pub(crate) fn reveal_main_window<R: Runtime>(app: &AppHandle<R>) -> Result<(), String> {
    let window = app
        .get_webview_window("main")
        .ok_or_else(|| "main window is unavailable".to_string())?;
    window.unminimize().map_err(|error| error.to_string())?;
    window.show().map_err(|error| error.to_string())?;
    window.set_focus().map_err(|error| error.to_string())
}

#[tauri::command]
#[specta::specta]
pub(crate) fn show_main_window(app: AppHandle) -> Result<(), String> {
    reveal_main_window(&app)
}

fn shortcut_presentation_platform() -> ShortcutPresentationPlatform {
    #[cfg(target_os = "macos")]
    {
        ShortcutPresentationPlatform::Macos
    }

    #[cfg(target_os = "windows")]
    {
        ShortcutPresentationPlatform::Windows
    }

    #[cfg(target_os = "linux")]
    {
        ShortcutPresentationPlatform::Linux
    }

    #[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
    {
        ShortcutPresentationPlatform::Generic
    }
}

/// Whether the system draws a translucent backdrop behind the window: every
/// window on macOS, and the main window where Windows 11 draws acrylic.
fn native_backdrop(label: &str) -> bool {
    #[cfg(target_os = "macos")]
    {
        let _ = label;
        true
    }
    #[cfg(target_os = "windows")]
    {
        label == "main" && windows::acrylic_supported()
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let _ = label;
        false
    }
}

#[tauri::command]
#[specta::specta]
pub(crate) fn get_window_presentation_capabilities(
    window: tauri::WebviewWindow,
) -> PresentationCapabilities {
    let native_backdrop = native_backdrop(window.label());
    PresentationCapabilities {
        native_backdrop,
        custom_scrollbars: cfg!(target_os = "windows"),
        custom_window_controls: cfg!(target_os = "windows"),
        custom_window_shape: cfg!(target_os = "windows") && !native_backdrop,
        shortcut_presentation_platform: shortcut_presentation_platform(),
    }
}

#[tauri::command]
#[specta::specta]
pub(crate) async fn get_titlebar_controls_center_y(
    window: tauri::WebviewWindow,
) -> Result<Option<f64>, String> {
    #[cfg(target_os = "macos")]
    {
        macos::titlebar_controls_center_y(window).await
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = window;
        Ok(None)
    }
}
