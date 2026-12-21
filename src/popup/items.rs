//! Popup entries: title, args, custom icon, subgroup, in display order.

use std::path::Path;

use crate::model::Group;

const LNK_EXTENSION: &str = "lnk";
const EXE_EXTENSION: &str = "exe";

#[derive(Debug, Clone, PartialEq)]
pub struct PopupItem {
    pub path: String,
    pub args: String,
    pub title: String,
    pub custom_icon: Option<String>,
    /// Name of the group a subgroup shortcut opens.
    pub subgroup: Option<String>,
}

/// Subgroup name from a `.lnk` description ending with the AppGroup suffix (case-insensitive).
pub fn subgroup_name(description: &str, suffix: &str) -> Option<String> {
    let (d, s) = (description.to_lowercase(), suffix.to_lowercase());
    if s.is_empty() || !d.ends_with(&s) {
        return None;
    }
    let cut = description.len() - suffix.len();
    description.get(..cut).map(|name| name.trim().to_string()).filter(|n| !n.is_empty())
}

pub fn is_lnk(path: &str) -> bool {
    Path::new(path).extension().is_some_and(|e| e.eq_ignore_ascii_case(LNK_EXTENSION))
}

pub fn is_exe(path: &str) -> bool {
    Path::new(path).extension().is_some_and(|e| e.eq_ignore_ascii_case(EXE_EXTENSION))
}

/// Tooltip, else the exe FileDescription (`describe`), else the file stem.
pub fn title_for(path: &str, tooltip: Option<&str>, describe: impl Fn(&str) -> Option<String>) -> String {
    if let Some(t) = tooltip.map(str::trim).filter(|t| !t.is_empty()) {
        return t.to_string();
    }
    let described = if is_exe(path) { describe(path).filter(|d| !d.trim().is_empty()) } else { None };
    described.unwrap_or_else(|| {
        Path::new(path).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| path.to_string())
    })
}

/// Entries of `group`; `Alphabetical` sorts by title, case-insensitively and stably.
pub fn build_items(
    group: &Group,
    describe: impl Fn(&str) -> Option<String>,
    subgroup_of: impl Fn(&str) -> Option<String>,
) -> Vec<PopupItem> {
    let mut items: Vec<PopupItem> = group
        .path
        .iter()
        .map(|(path, data)| PopupItem {
            path: path.clone(),
            args: data.args.clone().unwrap_or_default(),
            title: title_for(path, data.tooltip.as_deref(), &describe),
            custom_icon: data.icon.clone().filter(|i| !i.trim().is_empty()),
            subgroup: if is_lnk(path) { subgroup_of(path) } else { None },
        })
        .collect();
    if is_alphabetical(group) {
        items.sort_by_key(|i| i.title.to_lowercase());
    }
    items
}

pub fn is_alphabetical(group: &Group) -> bool {
    group.sort_mode() == "Alphabetical"
}
