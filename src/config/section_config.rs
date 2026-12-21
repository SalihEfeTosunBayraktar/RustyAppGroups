//! `[popup.sections]` of app.toml: geometry of section bands (shelves or columns) in the popup.

use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
pub struct SectionMetrics {
    /// Inner padding of a band around its cells.
    pub pad: u32,
    /// Space between two bands.
    pub gap: u32,
    /// Height of the label line of a named band.
    pub label_height: u32,
    pub label_inset: u32,
    pub radius: f32,
    pub label_opacity: f32,
}
