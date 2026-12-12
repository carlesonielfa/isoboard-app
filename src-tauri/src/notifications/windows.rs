use super::NotificationPermission;
use windows::core::HSTRING;
use windows::Data::Xml::Dom::XmlDocument;
use windows::Win32::Foundation::ERROR_NOT_FOUND;
use windows::Win32::System::Registry::{RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ};
use windows::UI::Notifications::{
    NotificationSetting, ToastNotification, ToastNotificationManager, ToastTemplateType,
};

/// Toasts from an unpackaged app need an AppUserModelID that Windows can
/// resolve to a display name. Development and release builds use separate IDs
/// so their notification settings stay separate.
fn app_id() -> (&'static str, &'static str) {
    if cfg!(debug_assertions) {
        ("app.isoboard.dev", "isoboard Dev")
    } else {
        ("app.isoboard", "isoboard")
    }
}

pub(super) fn setup() {
    if let Err(error) = register_app_id() {
        eprintln!("isoboard: could not register the notification app ID: {error}");
    }
}

fn register_app_id() -> windows::core::Result<()> {
    let (id, name) = app_id();
    let key = HSTRING::from(format!(r"Software\Classes\AppUserModelId\{id}"));
    let value: Vec<u16> = name.encode_utf16().chain(Some(0)).collect();
    // SAFETY: Every pointer refers to a NUL-terminated UTF-16 buffer that
    // outlives the call, and the byte length matches `value`.
    unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            &key,
            &HSTRING::from("DisplayName"),
            REG_SZ.0,
            Some(value.as_ptr().cast()),
            (value.len() * std::mem::size_of::<u16>()) as u32,
        )
        .ok()
    }
}

pub(super) fn open_settings() -> Result<(), String> {
    // explorer.exe exits with 1 even after it opens the URI, so only a launch
    // failure is an error.
    std::process::Command::new("explorer.exe")
        .arg("ms-settings:notifications")
        .spawn()
        .map(|_| ())
        .map_err(|error| error.to_string())
}

pub(super) async fn permission() -> Result<NotificationPermission, String> {
    tauri::async_runtime::spawn_blocking(current_permission)
        .await
        .map_err(|error| error.to_string())?
}

fn current_permission() -> Result<NotificationPermission, String> {
    let (id, _) = app_id();
    let notifier = ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(id))
        .map_err(|error| error.to_string())?;
    match notifier.Setting() {
        Ok(NotificationSetting::Enabled) => Ok(NotificationPermission::Granted),
        Ok(_) => Ok(NotificationPermission::Denied),
        // Windows reports no setting for an app ID without a Start menu
        // shortcut, such as a development build. Its toasts are still shown.
        Err(error) if error.code() == ERROR_NOT_FOUND.to_hresult() => {
            Ok(NotificationPermission::Granted)
        }
        Err(error) => Err(error.to_string()),
    }
}

pub(super) fn model_downloaded(model: &str) -> Result<(), String> {
    let name = crate::local_models::definition(model)
        .map(|definition| definition.name.as_str())
        .ok_or("Unknown local model.")?;
    deliver(
        "Model download complete",
        &format!("{name} is ready to use in isoboard."),
    )
}

pub(super) fn profile_model_updated(profile: &str, model: &str) -> Result<(), String> {
    deliver("Profile updated", &format!("“{profile}” now uses {model}."))
}

pub(super) fn still_running_in_tray() -> Result<(), String> {
    deliver(
        "isoboard is still running",
        "Open it again from its icon in the system tray.",
    )
}

fn deliver(title: &str, body: &str) -> Result<(), String> {
    toast(title, body).map_err(|error| error.to_string())
}

fn toast(title: &str, body: &str) -> windows::core::Result<()> {
    let template = ToastNotificationManager::GetTemplateContent(ToastTemplateType::ToastText02)?;
    let texts = template.GetElementsByTagName(&HSTRING::from("text"))?;
    set_text(&template, &texts.Item(0)?, title)?;
    set_text(&template, &texts.Item(1)?, body)?;
    let notification = ToastNotification::CreateToastNotification(&template)?;
    let (id, _) = app_id();
    ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(id))?.Show(&notification)
}

fn set_text(
    document: &XmlDocument,
    element: &windows::Data::Xml::Dom::IXmlNode,
    text: &str,
) -> windows::core::Result<()> {
    let node = document.CreateTextNode(&HSTRING::from(text))?;
    element.AppendChild(&node)?;
    Ok(())
}
