use serde::Deserialize;

/// `[popup_view.drop]`: files dragged onto the popup (Q46).
#[derive(Debug, Clone, Deserialize)]
pub struct DropConfig {
    /// Programs that must never get file names: shells, script hosts and the like.
    pub refused_exes: Vec<String>,
    /// Opacity of an item that cannot open the files.
    pub faded_opacity: f32,
    /// Accent fill behind an item that can, and under the pointer.
    pub glow_opacity: f32,
    pub over_opacity: f32,
    pub glow_stroke: f32,
    pub cache_minutes: u32,
    /// How often a drag that left is checked for its end.
    pub leave_poll_ms: u32,
    /// Longest argument string Windows takes.
    pub max_parameter_units: usize,
}
