//! Resolves the UI language from the `Language` setting.

use windows::Win32::Globalization::GetUserDefaultLocaleName;

const LOCALE_NAME_UNITS: usize = 85;
const TURKISH: &str = "tr";
const ENGLISH: &str = "en";

/// `setting` is "System", "tr" or "en"; `system_locale` looks like "tr-TR".
pub fn resolve(setting: &str, system_locale: &str) -> &'static str {
    let wanted = if setting.eq_ignore_ascii_case("system") { system_locale } else { setting };
    if wanted.to_lowercase().starts_with(TURKISH) { TURKISH } else { ENGLISH }
}

pub fn system_locale_name() -> String {
    let mut buf = [0u16; LOCALE_NAME_UNITS];
    // SAFETY: the buffer is valid for LOCALE_NAME_UNITS code units.
    let len = unsafe { GetUserDefaultLocaleName(&mut buf) };
    String::from_utf16_lossy(&buf[..(len.max(1) as usize - 1)])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explicit_setting_wins_over_system() {
        assert_eq!(resolve("en", "tr-TR"), "en");
        assert_eq!(resolve("TR", "en-US"), "tr");
    }

    #[test]
    fn system_follows_locale_with_english_fallback() {
        assert_eq!(resolve("System", "tr-TR"), "tr");
        assert_eq!(resolve("System", "de-DE"), "en");
    }
}
