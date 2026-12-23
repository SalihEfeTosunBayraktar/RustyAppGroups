use std::collections::BTreeMap;

use serde::Deserialize;

use super::theme_config::RgbaColor;
use crate::AppError;

/// `[forms]` in app.toml: metrics of the main window, editor, settings and import dialogs (DIPs).
#[derive(Debug, Clone, Deserialize)]
pub struct FormsConfig {
    pub window_class: String,
    pub software_render: bool,
    pub mica: bool,
    pub hidden_env: String,
    pub trim_after_close: bool,
    pub main_size: [f32; 2],
    pub editor_size: [f32; 2],
    pub settings_size: [f32; 2],
    pub import_size: [f32; 2],
    pub min_size: [f32; 2],
    pub pad_x: f32,
    pub pad_top: f32,
    pub pad_bottom: f32,
    pub header_gap: f32,
    pub title_h: f32,
    pub title_font: f32,
    pub title_weight: i32,
    pub section_h: f32,
    pub section_font: f32,
    pub section_weight: i32,
    pub body_font: f32,
    pub caption_font: f32,
    pub card_h: f32,
    pub card_h_compact: f32,
    pub card_gap: f32,
    pub card_radius: f32,
    pub card_pad: f32,
    pub text_gap: f32,
    pub leading_size: f32,
    pub leading_gap: f32,
    pub glyph_size: f32,
    pub glyph_view_box: f32,
    pub row_icon: f32,
    pub row_icon_gap: f32,
    pub control_h: f32,
    pub control_gap: f32,
    pub control_radius: f32,
    pub toggle_w: f32,
    pub toggle_h: f32,
    pub knob_r: f32,
    pub knob_r_off: f32,
    pub button_min_w: f32,
    pub button_pad: f32,
    pub icon_button: f32,
    pub segment_pad: f32,
    pub segment_pill_w: f32,
    pub segment_pill_h: f32,
    pub char_w: f32,
    pub text_w: f32,
    pub label_col_w: f32,
    pub desc_separator: String,
    pub preview_dir: String,
    pub text_pad: f32,
    pub check_size: f32,
    pub note_h: f32,
    pub empty_h: f32,
    pub link_h: f32,
    pub toolbar_h: f32,
    pub caret_w: f32,
    pub stroke: f32,
    pub scroll_step: f32,
    pub drag_threshold: f32,
    pub insert_line: f32,
    pub drag_alpha: f32,
    pub dim_alpha: f32,
    pub image_cache_max: usize,
    pub indent_x: f32,
    pub swatch_size: f32,
    pub swatch_gap: f32,
    pub color_dot_size: f32,
    pub section_accent_w: f32,
    pub picker_field_h: f32,
    pub picker_gap: f32,
    pub picker_bar_h: f32,
    pub picker_knob_r: f32,
    pub glyphs: BTreeMap<String, String>,
}

#[derive(Debug, Deserialize)]
pub(super) struct RawFormsPalette {
    accent: String,
    accent_hover: String,
    on_accent: String,
    control: String,
    control_hover: String,
    control_pressed: String,
    control_border: String,
    control_strong: String,
    error: String,
    section_color_alpha: f32,
    section_colors: Vec<String>,
}

/// Window colors beyond the shared palette, for one theme variant.
#[derive(Debug, Clone)]
pub struct FormsPalette {
    pub accent: RgbaColor,
    pub accent_hover: RgbaColor,
    pub on_accent: RgbaColor,
    pub control: RgbaColor,
    pub control_hover: RgbaColor,
    pub control_pressed: RgbaColor,
    pub control_border: RgbaColor,
    pub control_strong: RgbaColor,
    pub error: RgbaColor,
    pub section_color_alpha: f32,
    pub section_colors: Vec<String>,
}

impl RawFormsPalette {
    pub(super) fn resolve(self) -> Result<FormsPalette, AppError> {
        let c = |s: &str| RgbaColor::from_hex(s);
        for raw in &self.section_colors {
            RgbaColor::from_hex(raw)?;
        }
        Ok(FormsPalette {
            accent: c(&self.accent)?,
            accent_hover: c(&self.accent_hover)?,
            on_accent: c(&self.on_accent)?,
            control: c(&self.control)?,
            control_hover: c(&self.control_hover)?,
            control_pressed: c(&self.control_pressed)?,
            control_border: c(&self.control_border)?,
            control_strong: c(&self.control_strong)?,
            error: c(&self.error)?,
            section_color_alpha: self.section_color_alpha,
            section_colors: self.section_colors,
        })
    }
}

#[derive(Debug, Deserialize)]
pub(super) struct RawFormsTheme {
    pub(super) light: RawFormsPalette,
    pub(super) dark: RawFormsPalette,
}
