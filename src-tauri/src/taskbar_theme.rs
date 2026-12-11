//! The Windows taskbar's light or dark theme, which the tray icon follows.

use windows::core::{w, PCWSTR};
use windows::Win32::System::Registry::{
    RegCloseKey, RegGetValueW, RegNotifyChangeKeyValue, RegOpenKeyExW, HKEY, HKEY_CURRENT_USER,
    KEY_NOTIFY, REG_NOTIFY_CHANGE_LAST_SET, RRF_RT_REG_DWORD,
};

const PERSONALIZE: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");

/// True when the taskbar uses the light theme. Windows defaults to dark.
pub(crate) fn is_light() -> bool {
    let mut value = 0u32;
    let mut size = std::mem::size_of::<u32>() as u32;
    // SAFETY: `value` and `size` outlive the call, and `size` is the byte
    // length of `value`.
    let result = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            PERSONALIZE,
            w!("SystemUsesLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some((&mut value as *mut u32).cast()),
            Some(&mut size),
        )
    };
    result.is_ok() && value != 0
}

/// Calls `changed` on a background thread whenever the taskbar theme changes.
pub(crate) fn watch(changed: impl Fn() + Send + 'static) {
    let spawned = std::thread::Builder::new()
        .name("isoboard-taskbar-theme".into())
        .spawn(move || {
            let mut key = HKEY::default();
            // SAFETY: `key` outlives the call and receives the opened handle.
            let opened = unsafe {
                RegOpenKeyExW(HKEY_CURRENT_USER, PERSONALIZE, None, KEY_NOTIFY, &mut key)
            };
            if let Err(error) = opened.ok() {
                eprintln!("isoboard: could not watch the taskbar theme: {error}");
                return;
            }
            let mut light = is_light();
            // SAFETY: `key` stays open until the loop ends. The synchronous
            // call blocks this thread until a value under the key changes.
            while unsafe {
                RegNotifyChangeKeyValue(key, false, REG_NOTIFY_CHANGE_LAST_SET, None, false)
            }
            .is_ok()
            {
                let now = is_light();
                if now != light {
                    light = now;
                    changed();
                }
            }
            // SAFETY: `key` was opened above and is not used afterwards.
            let _ = unsafe { RegCloseKey(key) };
        });
    if let Err(error) = spawned {
        eprintln!("isoboard: could not watch the taskbar theme: {error}");
    }
}
