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
    pub legacy_icon_suffixes: Vec<String>,
    pub personalize_key: String,
    pub accent_key: String,
    pub accent_palette_value: String,
    pub accent_palette_index: usize,
    pub icon_memory_cache_max: usize,
    pub software_render: bool,
    pub probe_env: String,
    pub trace_env: String,
    pub preview: super::preview_config::PreviewConfig,
    pub peek: super::peek_config::PeekConfig,
    pub running: super::running_config::RunningConfig,
    pub drop: super::drop_config::DropConfig,
    pub search: super::search_config::SearchConfig,
}

#[derive(Debug, Deserialize)]
pub(super) struct RawPopupPalette {
    placeholder: String,
    acrylic_tint: String,
    fallback_surface: String,
    section_tints: Vec<String>,
    section_color_alpha: f32,
}

/// Popup-only colors for one theme variant.
#[derive(Debug, Clone)]
pub struct PopupPalette {
    pub placeholder: RgbaColor,
    pub acrylic_tint: RgbaColor,
    pub fallback_surface: RgbaColor,
    /// Alternating soft backgrounds of section bands.
    pub section_tints: Vec<RgbaColor>,
    /// Opacity applied to a section's user-chosen color.
    pub section_color_alpha: f32,
}

impl RawPopupPalette {
    pub(super) fn resolve(self) -> Result<PopupPalette, AppError> {
        Ok(PopupPalette {
            placeholder: RgbaColor::from_hex(&self.placeholder)?,
            acrylic_tint: RgbaColor::from_hex(&self.acrylic_tint)?,
            fallback_surface: RgbaColor::from_hex(&self.fallback_surface)?,
            section_tints: self.section_tints.iter().map(|c| RgbaColor::from_hex(c)).collect::<Result<_, _>>()?,
            section_color_alpha: self.section_color_alpha,
        })
    }
}

#[derive(Debug, Deserialize)]
pub(super) struct RawPopupTheme {
    pub(super) light: RawPopupPalette,
    pub(super) dark: RawPopupPalette,
}
