//! Popup theme resolution as a pure function over settings and registry values.

use crate::config::RgbaColor;

const CHANNEL_MAX: f32 = 255.0;
const PALETTE_ENTRY_BYTES: usize = 4;
const IMMERSIVE_COLOR_SET: &str = "ImmersiveColorSet";

/// `PopupTheme` setting values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PopupThemeMode {
    Light,
    Dark,
    AppMode,
    WindowsMode,
}

impl PopupThemeMode {
    /// Unknown values fall back to WindowsMode, the default.
    pub fn parse(raw: &str) -> Self {
        match raw {
            "Light" => Self::Light,
            "Dark" => Self::Dark,
            "AppMode" => Self::AppMode,
            _ => Self::WindowsMode,
        }
    }
}

/// Values read from `Themes\Personalize` and `Explorer\Accent`; `None` when absent.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ThemeInputs {
    pub system_uses_light: Option<bool>,
    pub apps_use_light: Option<bool>,
    pub color_prevalence: bool,
    pub enable_transparency: Option<bool>,
    pub accent_dark2: Option<RgbaColor>,
}

/// Concrete popup look: dark or light, accent tint (alpha applied) when active, and whether acrylic is enabled.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ResolvedTheme {
    pub dark: bool,
    pub accent_tint: Option<RgbaColor>,
    pub transparency: bool,
}

/// AppGroup rule: accent background only for WindowsMode + PopupAccentBackground + ColorPrevalence=1,
/// and then always dark. Missing light flags mean dark (as AppGroup reads them); missing transparency means on.
pub fn resolve(mode: PopupThemeMode, accent_background: bool, inputs: &ThemeInputs, tint_opacity: f32) -> ResolvedTheme {
    let transparency = inputs.enable_transparency.unwrap_or(true);
    if mode == PopupThemeMode::WindowsMode && accent_background && inputs.color_prevalence {
        let accent_tint = inputs.accent_dark2.map(|c| RgbaColor { a: tint_opacity, ..c });
        return ResolvedTheme { dark: true, accent_tint, transparency };
    }
    let dark = match mode {
        PopupThemeMode::Light => false,
        PopupThemeMode::Dark => true,
        PopupThemeMode::AppMode => !inputs.apps_use_light.unwrap_or(false),
        PopupThemeMode::WindowsMode => !inputs.system_uses_light.unwrap_or(false),
    };
    ResolvedTheme { dark, accent_tint: None, transparency }
}

/// Color `index` of the `AccentPalette` binary value (RGBA entries).
pub fn palette_color(bytes: &[u8], index: usize) -> Option<RgbaColor> {
    let start = index * PALETTE_ENTRY_BYTES;
    let entry = bytes.get(start..start + PALETTE_ENTRY_BYTES)?;
    let c = |v: u8| f32::from(v) / CHANNEL_MAX;
    Some(RgbaColor { r: c(entry[0]), g: c(entry[1]), b: c(entry[2]), a: 1.0 })
}

/// Whether a `WM_SETTINGCHANGE` name announces a theme or accent change.
pub fn is_theme_setting(name: Option<&str>) -> bool {
    name == Some(IMMERSIVE_COLOR_SET)
}
