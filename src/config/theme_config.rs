use serde::Deserialize;

use super::forms_config::{FormsPalette, RawFormsTheme};
use super::popup_config::{PopupPalette, RawPopupTheme};
use crate::AppError;

const HEX_RGB_LEN: usize = 6;
const HEX_RGBA_LEN: usize = 8;
const CHANNEL_MAX: f32 = 255.0;

/// Normalized RGBA color, ready for Direct2D.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RgbaColor {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl RgbaColor {
    pub fn from_hex(raw: &str) -> Result<Self, AppError> {
        let hex = raw.trim().strip_prefix('#').unwrap_or(raw.trim());
        if !hex.is_ascii() || (hex.len() != HEX_RGB_LEN && hex.len() != HEX_RGBA_LEN) {
            return Err(AppError::Config(format!("invalid hex color '{raw}'")));
        }
        let byte = |i: usize| -> Result<f32, AppError> {
            u8::from_str_radix(&hex[i..i + 2], 16)
                .map(|v| f32::from(v) / CHANNEL_MAX)
                .map_err(|_| AppError::Config(format!("invalid hex color '{raw}'")))
        };
        let a = if hex.len() == HEX_RGBA_LEN { byte(6)? } else { 1.0 };
        Ok(Self { r: byte(0)?, g: byte(2)?, b: byte(4)?, a })
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct FontSizes {
    pub title: f32,
    pub body: f32,
    pub caption: f32,
}

#[derive(Debug, Deserialize)]
struct RawPalette {
    surface: String,
    text_primary: String,
    text_secondary: String,
    border: String,
    card_fill: String,
    card_stroke: String,
    hover: String,
    pressed: String,
}

/// Resolved colors for one theme variant.
#[derive(Debug, Clone)]
pub struct Palette {
    pub surface: RgbaColor,
    pub text_primary: RgbaColor,
    pub text_secondary: RgbaColor,
    pub border: RgbaColor,
    pub card_fill: RgbaColor,
    pub card_stroke: RgbaColor,
    pub hover: RgbaColor,
    pub pressed: RgbaColor,
}

impl RawPalette {
    fn resolve(self) -> Result<Palette, AppError> {
        let c = |s: &str| RgbaColor::from_hex(s);
        Ok(Palette {
            surface: c(&self.surface)?,
            text_primary: c(&self.text_primary)?,
            text_secondary: c(&self.text_secondary)?,
            border: c(&self.border)?,
            card_fill: c(&self.card_fill)?,
            card_stroke: c(&self.card_stroke)?,
            hover: c(&self.hover)?,
            pressed: c(&self.pressed)?,
        })
    }
}

#[derive(Debug, Deserialize)]
struct RawTheme {
    font_family: String,
    accent_tint_opacity: f32,
    font_sizes: FontSizes,
    light: RawPalette,
    dark: RawPalette,
    popup: RawPopupTheme,
    forms: RawFormsTheme,
}

#[derive(Debug, Clone)]
pub struct ThemeConfig {
    pub font_family: String,
    pub accent_tint_opacity: f32,
    pub font_sizes: FontSizes,
    pub light: Palette,
    pub dark: Palette,
    pub popup_light: PopupPalette,
    pub popup_dark: PopupPalette,
    pub forms_light: FormsPalette,
    pub forms_dark: FormsPalette,
}

impl ThemeConfig {
    pub fn from_toml_str(source: &str) -> Result<Self, AppError> {
        let raw: RawTheme = toml::from_str(source)
            .map_err(|err| AppError::Config(format!("failed to parse theme.toml: {err}")))?;
        Ok(Self {
            font_family: raw.font_family,
            accent_tint_opacity: raw.accent_tint_opacity,
            font_sizes: raw.font_sizes,
            light: raw.light.resolve()?,
            dark: raw.dark.resolve()?,
            popup_light: raw.popup.light.resolve()?,
            popup_dark: raw.popup.dark.resolve()?,
            forms_light: raw.forms.light.resolve()?,
            forms_dark: raw.forms.dark.resolve()?,
        })
    }
}
