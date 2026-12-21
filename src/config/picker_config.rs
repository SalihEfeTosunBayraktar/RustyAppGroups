//! `[picker]` and `[heal]` of app.toml: running-app picker and moved-app resolution.

use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
pub struct PickerConfig {
    pub title_chars: usize,
    pub path_chars: usize,
    pub skip_classes: Vec<String>,
    pub frame_host_exe: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct HealConfig {
    pub version_depth: usize,
    pub start_menu_depth: usize,
    pub start_menu_subdir: String,
    /// Environment variables whose folders hold a Start menu.
    pub start_menu_roots: Vec<String>,
}
