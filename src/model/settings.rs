use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::atomic::write_atomic;
use crate::config::embedded_app;
use crate::AppError;

macro_rules! default_fn {
    ($name:ident, $ty:ty, $field:ident) => {
        fn $name() -> $ty {
            embedded_app().settings_defaults.$field.clone()
        }
    };
}

default_fn!(d_tray, bool, show_system_tray_icon);
default_fn!(d_startup, bool, run_at_startup);
default_fn!(d_updates, bool, check_for_updates_on_startup);
default_fn!(d_win_anim, bool, enable_window_slide_animation);
default_fn!(d_content_anim, bool, enable_content_slide_animation);
default_fn!(d_app_theme, String, app_theme);
default_fn!(d_popup_theme, String, popup_theme);
default_fn!(d_accent, bool, popup_accent_background);
default_fn!(d_launch_all, bool, enable_launch_all);
default_fn!(d_language, String, language);

fn d_hover_preview() -> bool {
    embedded_app().popup_view.preview.default_enabled
}

fn d_peek() -> bool {
    embedded_app().popup_view.peek.default_enabled
}

/// `settings.json` (PascalCase). Unknown keys are preserved.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Settings {
    #[serde(default = "d_tray")]
    pub show_system_tray_icon: bool,
    #[serde(default = "d_startup")]
    pub run_at_startup: bool,
    #[serde(default = "d_updates")]
    pub check_for_updates_on_startup: bool,
    #[serde(default = "d_win_anim")]
    pub enable_window_slide_animation: bool,
    #[serde(default = "d_content_anim")]
    pub enable_content_slide_animation: bool,
    #[serde(default = "d_app_theme")]
    pub app_theme: String,
    #[serde(default = "d_popup_theme")]
    pub popup_theme: String,
    #[serde(default = "d_accent")]
    pub popup_accent_background: bool,
    #[serde(default = "d_launch_all")]
    pub enable_launch_all: bool,
    #[serde(default = "d_language")]
    pub language: String,
    /// Q21 window thumbnails when a popup item is hovered.
    #[serde(default = "d_hover_preview")]
    pub enable_item_hover_preview: bool,
    /// Q27 peek of a group when its pinned taskbar button is hovered.
    #[serde(default = "d_peek")]
    pub enable_taskbar_peek: bool,
    /// Q44 notice of a newer release. A key of our own, off unless chosen here: AppGroup's
    /// `CheckForUpdatesOnStartup` is stored true in existing files and must not switch it on.
    #[serde(default)]
    pub notify_new_version: bool,
    /// Q50: create a bug report without listing its contents first.
    #[serde(default)]
    pub skip_bug_report_notice: bool,
    #[serde(flatten)]
    pub extra: IndexMap<String, Value>,
}

impl Default for Settings {
    fn default() -> Self {
        serde_json::from_str("{}").expect("empty object yields defaults")
    }
}

impl Settings {
    pub fn from_json_str(source: &str) -> Result<Self, AppError> {
        if source.trim().is_empty() {
            return Ok(Self::default());
        }
        serde_json::from_str(source).map_err(|e| AppError::Storage(format!("parse settings.json: {e}")))
    }

    /// A missing file yields defaults.
    pub fn load(path: &std::path::Path) -> Result<Self, AppError> {
        match std::fs::read_to_string(path) {
            Ok(text) => Self::from_json_str(text.trim_start_matches('\u{feff}')),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(AppError::Storage(format!("read {}: {e}", path.display()))),
        }
    }

    pub fn save(&self, path: &std::path::Path, temp_suffix: &str) -> Result<(), AppError> {
        let text = serde_json::to_string_pretty(self)
            .map_err(|e| AppError::Storage(format!("serialize settings.json: {e}")))?;
        write_atomic(path, temp_suffix, text.as_bytes())
    }
}
