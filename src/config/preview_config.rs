//! `[popup_view.preview]` of app.toml: live window previews shown when an item is hovered (Q21). DIPs unless noted.

use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
pub struct PreviewConfig {
    pub window_class: String,
    /// Default of the `EnableItemHoverPreview` setting.
    pub default_enabled: bool,
    /// Hover time on an item before its windows are looked up and shown.
    pub hover_delay_ms: u32,
    /// Time the preview stays after the pointer left both the item and the preview.
    pub hide_grace_ms: u32,
    pub max_windows: usize,
    pub thumb_max_width: f32,
    pub thumb_max_height: f32,
    /// Smallest thumbnail area height, so very wide windows still get a usable target.
    pub thumb_min_height: f32,
    pub padding: f32,
    pub gap: f32,
    /// Inner padding of a thumbnail box (its hover fill) around thumbnail and title.
    pub box_padding: f32,
    pub title_gap: f32,
    pub title_height: f32,
    pub title_font_size: f32,
    pub radius: f32,
    /// Distance between the popup and the preview window.
    pub offset: f32,
    pub tooltip_max_width: f32,
    pub tooltip_min_width: f32,
    pub tooltip_line_gap: f32,
    pub path_font_size: f32,
}
