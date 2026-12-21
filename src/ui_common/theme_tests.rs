use super::theme::*;
use crate::config::RgbaColor;

const ACCENT: RgbaColor = RgbaColor { r: 0.0, g: 0.2, b: 0.4, a: 1.0 };

fn inputs(system: bool, apps: bool, prevalence: bool) -> ThemeInputs {
    ThemeInputs {
        system_uses_light: Some(system),
        apps_use_light: Some(apps),
        color_prevalence: prevalence,
        enable_transparency: Some(true),
        accent_dark2: Some(ACCENT),
    }
}

#[test]
fn fixed_modes_ignore_registry() {
    let i = inputs(true, true, true);
    assert!(!resolve(PopupThemeMode::Light, true, &i, 0.8).dark);
    assert!(resolve(PopupThemeMode::Dark, true, &i, 0.8).dark);
    assert_eq!(resolve(PopupThemeMode::Dark, true, &i, 0.8).accent_tint, None);
}

#[test]
fn app_and_windows_mode_follow_their_own_flag() {
    let i = inputs(false, true, false);
    assert!(!resolve(PopupThemeMode::AppMode, true, &i, 0.8).dark);
    assert!(resolve(PopupThemeMode::WindowsMode, true, &i, 0.8).dark);
}

#[test]
fn accent_needs_windows_mode_setting_and_prevalence() {
    let on = resolve(PopupThemeMode::WindowsMode, true, &inputs(true, true, true), 0.8);
    assert!(on.dark);
    assert_eq!(on.accent_tint, Some(RgbaColor { a: 0.8, ..ACCENT }));
    assert_eq!(resolve(PopupThemeMode::WindowsMode, false, &inputs(true, true, true), 0.8).accent_tint, None);
    assert_eq!(resolve(PopupThemeMode::WindowsMode, true, &inputs(true, true, false), 0.8).accent_tint, None);
    assert_eq!(resolve(PopupThemeMode::AppMode, true, &inputs(true, true, true), 0.8).accent_tint, None);
}

#[test]
fn missing_flag_means_dark_and_unknown_mode_is_windows() {
    let none = ThemeInputs::default();
    let r = resolve(PopupThemeMode::WindowsMode, true, &none, 0.8);
    assert!(r.dark);
    assert!(r.transparency, "missing EnableTransparency defaults to enabled");
    assert_eq!(PopupThemeMode::parse("whatever"), PopupThemeMode::WindowsMode);
    assert_eq!(PopupThemeMode::parse("AppMode"), PopupThemeMode::AppMode);
}

#[test]
fn transparency_flag_propagates_with_and_without_accent() {
    let off = ThemeInputs { enable_transparency: Some(false), ..inputs(false, false, false) };
    assert!(!resolve(PopupThemeMode::WindowsMode, true, &off, 0.8).transparency);
    assert!(!resolve(PopupThemeMode::Light, false, &off, 0.8).transparency);
    let accent_off = ThemeInputs { enable_transparency: Some(false), ..inputs(true, true, true) };
    let r = resolve(PopupThemeMode::WindowsMode, true, &accent_off, 0.8);
    assert!(!r.transparency);
    assert!(r.accent_tint.is_some());
    assert!(resolve(PopupThemeMode::Dark, false, &inputs(false, false, false), 0.8).transparency);
}

#[test]
fn palette_entry_is_rgba_and_bounds_checked() {
    let mut bytes = vec![0u8; 32];
    bytes[20..24].copy_from_slice(&[255, 0, 51, 0]);
    let c = palette_color(&bytes, 5).unwrap();
    assert_eq!((c.r, c.g, c.a), (1.0, 0.0, 1.0));
    assert!((c.b - 0.2).abs() < 1e-6);
    assert_eq!(palette_color(&bytes, 8), None);
}

#[test]
fn only_immersive_color_set_is_a_theme_change() {
    assert!(is_theme_setting(Some("ImmersiveColorSet")));
    assert!(!is_theme_setting(Some("TraySettings")));
    assert!(!is_theme_setting(None));
}
