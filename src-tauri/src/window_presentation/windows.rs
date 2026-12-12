//! The acrylic backdrop behind the main window on Windows 11.

use std::sync::OnceLock;

use tauri::window::{Effect, EffectsBuilder};
use tauri::{Runtime, WebviewWindow};
use windows::core::w;
use windows::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ};

/// DWM draws acrylic itself from this build on. Earlier builds only offer an
/// older blur that lags while the window moves or resizes.
const NATIVE_ACRYLIC_BUILD: u32 = 22523;

pub(super) fn acrylic_supported() -> bool {
    static SUPPORTED: OnceLock<bool> = OnceLock::new();
    *SUPPORTED.get_or_init(|| build_number().is_some_and(|build| build >= NATIVE_ACRYLIC_BUILD))
}

pub(super) fn apply_acrylic<R: Runtime>(window: &WebviewWindow<R>) -> Result<(), String> {
    window
        .set_effects(EffectsBuilder::new().effect(Effect::Acrylic).build())
        .map_err(|error| error.to_string())
}

fn build_number() -> Option<u32> {
    let mut buffer = [0u16; 32];
    let mut size = std::mem::size_of_val(&buffer) as u32;
    // SAFETY: `buffer` and `size` outlive the call, and `size` is the byte
    // length of `buffer`.
    let result = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            w!(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion"),
            w!("CurrentBuildNumber"),
            RRF_RT_REG_SZ,
            None,
            Some(buffer.as_mut_ptr().cast()),
            Some(&mut size),
        )
    };
    result.ok().ok()?;
    let end = buffer
        .iter()
        .position(|&unit| unit == 0)
        .unwrap_or(buffer.len());
    String::from_utf16(&buffer[..end]).ok()?.trim().parse().ok()
}
