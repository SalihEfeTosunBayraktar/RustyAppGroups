use std::collections::BTreeMap;

use serde::Deserialize;

/// `[menu_view]` of app.toml: the app's own menu (DIPs).
#[derive(Debug, Clone, Deserialize)]
pub struct MenuView {
    pub window_class: String,
    pub min_width: f32,
    pub pad: f32,
    pub radius: f32,
    pub row_height: f32,
    pub row_radius: f32,
    pub row_pad: f32,
    pub separator_height: f32,
    pub font_size: f32,
    pub icon_size: f32,
    pub icon_view_box: f32,
    pub icon_gap: f32,
    pub pill_width: f32,
    pub pill_height: f32,
    /// Margin around the panel that holds the shadow.
    pub shadow: f32,
    pub shadow_drop: f32,
    /// Alpha of each of the stacked shadow layers.
    pub shadow_alpha: f32,
    /// SVG path data by icon key.
    pub icons: BTreeMap<String, String>,
}
