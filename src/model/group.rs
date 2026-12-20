use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::config::{embedded_app, GroupDefaults};

/// One launcher entry. Missing optional fields stay `None` and serialize as `null`, as AppGroup does.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PathData {
    #[serde(default)]
    pub tooltip: Option<String>,
    #[serde(default)]
    pub args: Option<String>,
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(flatten)]
    pub extra: IndexMap<String, Value>,
}

/// One group. Optional fields keep absence on round-trip; use the accessors for effective values.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Group {
    #[serde(default)]
    pub group_name: String,
    #[serde(default)]
    pub group_header: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group_col: Option<i64>,
    #[serde(default)]
    pub group_icon: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub show_labels: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label_size: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label_position: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub header_position: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layout: Option<String>,
    #[serde(default)]
    pub path: IndexMap<String, PathData>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub show_on_tray: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sort_mode: Option<String>,
    #[serde(flatten)]
    pub extra: IndexMap<String, Value>,
}

impl Group {
    /// A new group with the given name and defaults for everything else.
    pub fn named(name: &str) -> Self {
        Self { group_name: name.to_string(), ..Self::default() }
    }

    fn defaults() -> &'static GroupDefaults {
        &embedded_app().group_defaults
    }

    pub fn columns(&self) -> i64 {
        self.group_col.unwrap_or(Self::defaults().group_col)
    }

    pub fn labels_shown(&self) -> bool {
        self.show_labels.unwrap_or(Self::defaults().show_labels)
    }

    pub fn label_size(&self) -> i64 {
        self.label_size.unwrap_or(Self::defaults().label_size)
    }

    pub fn label_position(&self) -> &str {
        self.label_position.as_deref().unwrap_or(&Self::defaults().label_position)
    }

    pub fn header_position(&self) -> &str {
        self.header_position.as_deref().unwrap_or(&Self::defaults().header_position)
    }

    pub fn layout(&self) -> &str {
        self.layout.as_deref().unwrap_or(&Self::defaults().layout)
    }

    pub fn on_tray(&self) -> bool {
        self.show_on_tray.unwrap_or(Self::defaults().show_on_tray)
    }

    pub fn sort_mode(&self) -> &str {
        self.sort_mode.as_deref().unwrap_or(&Self::defaults().sort_mode)
    }
}
