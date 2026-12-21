use serde::Deserialize;

use super::theme_config::RgbaColor;
use crate::AppError;

/// `[popup_view]` in app.toml: popup drawing, window and shell details.
#[derive(Debug, Clone, Deserialize)]
pub struct PopupView {
    pub window_class: String,
    pub label_max_width_inset: u32,
    pub label_icon_top: u32,
    pub label_icon_bottom: u32,
    pub right_label_icon_margin: u32,
    pub right_label_text_reserve: u32,
    pub header_margin_left: u32,
    pub header_margin_left_card: u32,
    pub header_margin_right: u32,
    pub edit_padding: u32,
    pub edit_padding_card: u32,
    pub edit_glyph_size: u32,
    pub header_font_size: f32,
    pub label_opacity: f32,
    pub hover_radius: f32,
    pub card_border: f32,
    pub padding_top_no_header: u32,
    pub slide_extra_offset: u32,
    pub taskbar_thickness: u32,
    pub autohide_taskbar_height: u32,
    pub refresh_fallback_ms: u32,
    pub scroll_step: f32,
    pub drag_threshold_px: i32,
    pub edit_icon_view_box: f32,
    pub edit_icon_path: String,
    pub pinned_taskbar_dir: String,
    pub bw_icon_suffix: String,
    pub personalize_key: String,
    pub accent_key: String,
    pub accent_palette_value: String,
    pub accent_palette_index: usize,
    pub icon_memory_cache_max: usize,
    pub software_render: bool,
    pub probe_env: String,
}

#[derive(Debug, Deserialize)]
pub(super) struct RawPopupPalette {
    placeholder: String,
    fallback_surface: String,
}

/// Popup-only colors for one theme variant.
#[derive(Debug, Clone)]
pub struct PopupPalette {
    pub placeholder: RgbaColor,
    pub fallback_surface: RgbaColor,
}

impl RawPopupPalette {
    pub(super) fn resolve(self) -> Result<PopupPalette, AppError> {
        Ok(PopupPalette {
            placeholder: RgbaColor::from_hex(&self.placeholder)?,
            fallback_surface: RgbaColor::from_hex(&self.fallback_surface)?,
        })
    }
}

#[derive(Debug, Deserialize)]
pub(super) struct RawPopupTheme {
    pub(super) light: RawPopupPalette,
    pub(super) dark: RawPopupPalette,
}
