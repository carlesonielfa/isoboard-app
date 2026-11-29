//! Capture status in the menu bar while the floating overlay is transient.

use tauri::{AppHandle, Manager, Runtime};

use crate::capture::{CaptureFailureCode, CaptureStatus};

pub(crate) fn status_label(status: &CaptureStatus) -> std::borrow::Cow<'static, str> {
    if let CaptureStatus::DownloadingModel {
        downloaded_bytes,
        total_bytes,
        ..
    } = status
    {
        let percent = downloaded_bytes.saturating_mul(100) / (*total_bytes).max(1);
        return format!("Downloading model · {}%", percent.min(100)).into();
    }
    let label = match status {
        CaptureStatus::Idle { .. } => "No capture in progress",
        CaptureStatus::Started { source, .. } => match source {
            crate::capture::CaptureSource::Region => "Select a region",
            crate::capture::CaptureSource::File => "Choose an image",
        },
        CaptureStatus::ImageReady { .. } => "Image selected · Processing",
        CaptureStatus::DownloadingModel { .. } => "Downloading model",
        CaptureStatus::LoadingModel { .. } => "Loading model",
        CaptureStatus::Processing { .. } => "Processing image",
        CaptureStatus::Completed { .. } => "Copied to clipboard",
        CaptureStatus::Cancelled { .. } => "Capture cancelled",
        CaptureStatus::Failed { code, .. } => match code {
            CaptureFailureCode::PermissionDenied => "Screen access needed",
            CaptureFailureCode::Inference => "Provider failed",
            CaptureFailureCode::Clipboard => "Clipboard failed",
            _ => "Capture failed",
        },
    };
    label.into()
}

/// The menu bar tooltip. Between captures it names a ready app update, which the
/// attention dot on the icon points at.
fn tooltip(status: &CaptureStatus, ready_update: Option<&str>) -> String {
    match (status, ready_update) {
        (CaptureStatus::Idle { .. }, Some(version)) => {
            format!("isoboard · Version {version} is ready to install")
        }
        _ => format!("isoboard · {}", status_label(status)),
    }
}

fn set_tooltip<R: Runtime>(app: &AppHandle<R>, status: &CaptureStatus) {
    let Some(tray) = app.tray_by_id("main") else {
        return;
    };
    let ready = app
        .try_state::<std::sync::Arc<crate::updates::UpdateManager>>()
        .and_then(|updates| updates.ready_version());
    if let Err(error) = tray.set_tooltip(Some(tooltip(status, ready.as_deref()))) {
        eprintln!("isoboard: could not update capture tooltip: {error}");
    }
}

/// Refreshes the menu bar tooltip after the app update status changes.
pub(crate) fn refresh_tooltip<R: Runtime>(app: &AppHandle<R>) {
    if let Some(capture) = app.try_state::<crate::capture::CaptureCoordinator>() {
        set_tooltip(app, &capture.snapshot());
    }
}

pub(crate) fn update<R: Runtime>(app: &AppHandle<R>, status: &CaptureStatus) {
    if app.tray_by_id("main").is_some() {
        set_tooltip(app, status);
        if let Err(error) = crate::history::refresh_tray_menu(app) {
            eprintln!("isoboard: could not update capture menu: {error}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::tooltip;
    use crate::capture::CaptureStatus;

    #[test]
    fn idle_tooltip_names_a_ready_update() {
        let idle = CaptureStatus::Idle { sequence: 0 };
        assert_eq!(tooltip(&idle, None), "isoboard · No capture in progress");
        assert_eq!(
            tooltip(&idle, Some("1.3.0")),
            "isoboard · Version 1.3.0 is ready to install"
        );
    }
}
