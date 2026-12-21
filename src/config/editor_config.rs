//! Editor and settings window choices (stored value + locale key), from `[editor]` in app.toml.

use serde::Deserialize;

/// A stored value and the locale key of its label.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct Choice {
    pub value: String,
    pub label: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct EditorConfig {
    pub sort_modes: Vec<Choice>,
    pub layouts: Vec<Choice>,
    pub header_positions: Vec<Choice>,
    pub label_positions: Vec<Choice>,
    /// Icon kinds: regular file, then the grid edges.
    pub grid_edges: Vec<u32>,
    pub item_patterns: Vec<String>,
    pub backup_patterns: Vec<String>,
    pub image_patterns: Vec<String>,
    pub app_themes: Vec<Choice>,
    pub popup_themes: Vec<Choice>,
    pub languages: Vec<Choice>,
}

impl EditorConfig {
    /// Index of `value` in `choices` (case-insensitive), or 0.
    pub fn index_of(choices: &[Choice], value: &str) -> usize {
        choices.iter().position(|c| c.value.eq_ignore_ascii_case(value)).unwrap_or(0)
    }
}
