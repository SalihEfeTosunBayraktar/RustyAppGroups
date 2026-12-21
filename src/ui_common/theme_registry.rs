//! Reads the theme inputs from HKCU.

use windows::core::PCWSTR;
use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_BINARY, RRF_RT_REG_DWORD};

use super::theme::{palette_color, ThemeInputs};
use crate::config::PopupView;

const PALETTE_MAX_BYTES: usize = 64;

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

fn read_dword(key: &str, value: &str) -> Option<u32> {
    let (k, v) = (wide(key), wide(value));
    let mut data = 0u32;
    let mut size = std::mem::size_of::<u32>() as u32;
    // SAFETY: Output buffer and size describe a live u32.
    let status = unsafe {
        RegGetValueW(HKEY_CURRENT_USER, PCWSTR(k.as_ptr()), PCWSTR(v.as_ptr()), RRF_RT_REG_DWORD, None, Some((&mut data as *mut u32).cast()), Some(&mut size))
    };
    status.is_ok().then_some(data)
}

fn read_binary(key: &str, value: &str) -> Option<Vec<u8>> {
    let (k, v) = (wide(key), wide(value));
    let mut data = vec![0u8; PALETTE_MAX_BYTES];
    let mut size = data.len() as u32;
    // SAFETY: Output buffer and size describe `data`.
    let status = unsafe {
        RegGetValueW(HKEY_CURRENT_USER, PCWSTR(k.as_ptr()), PCWSTR(v.as_ptr()), RRF_RT_REG_BINARY, None, Some(data.as_mut_ptr().cast()), Some(&mut size))
    };
    status.is_ok().then(|| {
        data.truncate(size as usize);
        data
    })
}

/// Current values of SystemUsesLightTheme, AppsUseLightTheme, ColorPrevalence, EnableTransparency and the accent palette.
pub fn read_inputs(view: &PopupView) -> ThemeInputs {
    let key = view.personalize_key.as_str();
    ThemeInputs {
        system_uses_light: read_dword(key, "SystemUsesLightTheme").map(|v| v == 1),
        apps_use_light: read_dword(key, "AppsUseLightTheme").map(|v| v == 1),
        color_prevalence: read_dword(key, "ColorPrevalence") == Some(1),
        enable_transparency: read_dword(key, "EnableTransparency").map(|v| v == 1),
        accent_dark2: read_binary(&view.accent_key, &view.accent_palette_value)
            .and_then(|b| palette_color(&b, view.accent_palette_index)),
    }
}
