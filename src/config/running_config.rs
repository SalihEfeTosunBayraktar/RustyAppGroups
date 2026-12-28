use serde::Deserialize;

/// `[popup_view.running]`: the line under a running app's icon (DIPs).
#[derive(Debug, Clone, Deserialize)]
pub struct RunningConfig {
    pub width: f32,
    pub height: f32,
    /// Distance below the icon.
    pub gap: f32,
    pub opacity: f32,
    /// Programs whose windows say nothing about which item they belong to.
    pub host_exes: Vec<String>,
}
