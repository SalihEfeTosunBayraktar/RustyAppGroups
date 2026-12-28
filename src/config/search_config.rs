use serde::Deserialize;

/// `[popup_view.search]`: how the typed search and the keyboard selection look (DIPs).
#[derive(Debug, Clone, Deserialize)]
pub struct SearchConfig {
    pub icon_path: String,
    pub icon_view_box: f32,
    pub icon_size: f32,
    pub gap: f32,
    /// Height of the pill that holds the text in a popup without a header.
    pub chip_height: f32,
    pub chip_top: f32,
    pub chip_pad: f32,
    /// Outline of the item selected with the keyboard.
    pub ring_width: f32,
    pub ring_opacity: f32,
}
