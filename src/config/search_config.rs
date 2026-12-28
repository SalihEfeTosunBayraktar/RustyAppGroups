use serde::Deserialize;

/// `[popup_view.search]`: the search field and the keyboard selection (DIPs).
#[derive(Debug, Clone, Deserialize)]
pub struct SearchConfig {
    pub icon_path: String,
    pub icon_view_box: f32,
    pub icon_size: f32,
    pub gap: f32,
    /// The field: height, inner padding and side margin in a popup without a header.
    pub field_height: f32,
    pub pad: f32,
    pub band_margin: f32,
    /// What a popup without a header grows by to hold the field.
    pub band_height: f32,
    /// How far the name and the field slide while morphing.
    pub slide: f32,
    pub caret_width: f32,
    pub caret_height: f32,
    /// Length of the morph, and how long an empty field stays.
    pub morph_ms: u32,
    pub idle_ms: u32,
    /// Outline of the item selected with the keyboard.
    pub ring_width: f32,
    pub ring_opacity: f32,
}
