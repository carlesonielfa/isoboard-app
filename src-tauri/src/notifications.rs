#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
use macos as platform;
#[cfg(target_os = "windows")]
mod windows;
#[cfg(target_os = "windows")]
use self::windows as platform;

#[derive(Clone, Copy, Debug, serde::Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub(crate) enum NotificationPermission {
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    Required,
    #[cfg_attr(not(any(target_os = "macos", target_os = "windows")), allow(dead_code))]
    Granted,
    #[cfg_attr(not(any(target_os = "macos", target_os = "windows")), allow(dead_code))]
    Denied,
    #[cfg_attr(target_os = "windows", allow(dead_code))]
    Unsupported,
}

pub(crate) fn setup() {
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    platform::setup();
}

#[tauri::command]
#[specta::specta]
pub(crate) async fn get_notification_permission() -> Result<NotificationPermission, String> {
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    return platform::permission().await;
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    Ok(NotificationPermission::Unsupported)
}

#[tauri::command]
#[specta::specta]
pub(crate) async fn request_notification_permission() -> Result<NotificationPermission, String> {
    #[cfg(target_os = "macos")]
    return macos::request_permission().await;
    // Windows has no permission prompt. Users turn toasts off in Settings.
    #[cfg(target_os = "windows")]
    return platform::permission().await;
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    Ok(NotificationPermission::Unsupported)
}

#[tauri::command]
#[specta::specta]
pub(crate) fn open_notification_settings() -> Result<(), String> {
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    return platform::open_settings();
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    Err("Notification settings are not available on this platform.".into())
}

/// Tell the user a Profile moved to a new model after its download finished.
pub(crate) fn profile_model_updated(profile: &str, model: &str) {
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    {
        let (profile, model) = (profile.to_owned(), model.to_owned());
        tauri::async_runtime::spawn(async move {
            if matches!(
                platform::permission().await,
                Ok(NotificationPermission::Granted)
            ) {
                if let Err(error) = platform::profile_model_updated(&profile, &model) {
                    eprintln!("isoboard: could not send profile update notification: {error}");
                }
            }
        });
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let _ = (profile, model);
}

pub(crate) fn model_downloaded(model: &str) {
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    {
        let model = model.to_owned();
        tauri::async_runtime::spawn(async move {
            if matches!(
                platform::permission().await,
                Ok(NotificationPermission::Granted)
            ) {
                if let Err(error) = platform::model_downloaded(&model) {
                    eprintln!("isoboard: could not send model download notification: {error}");
                }
            }
        });
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let _ = model;
}

/// Tell the user, the first time the window closes, that isoboard keeps running
/// in the system tray.
#[cfg(target_os = "windows")]
pub(crate) fn still_running_in_tray() {
    tauri::async_runtime::spawn(async {
        if matches!(
            platform::permission().await,
            Ok(NotificationPermission::Granted)
        ) {
            if let Err(error) = platform::still_running_in_tray() {
                eprintln!("isoboard: could not send tray notification: {error}");
            }
        }
    });
}
