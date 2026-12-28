//! Save validation (name, icon, uniqueness, columns), as AppGroup's editor checks it.

use super::icon_files::IconChoice;
use crate::config::embedded_app;
use crate::icons::grid::grid_allowed;
use crate::import::rewrite::is_valid_group_name;
use crate::model::{Group, GroupStore};

const MIN_COLUMNS: i64 = 1;
const GRID3_EDGE: u32 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Invalid {
    NameRequired,
    NameInvalid,
    NameTaken,
    IconRequired,
    Grid3NeedsItems,
    ColumnsInvalid,
    ShortcutTaken,
}

impl Invalid {
    /// Locale key of the message shown in the editor.
    pub fn locale_key(self) -> &'static str {
        match self {
            Self::NameRequired => "dialog.name_required",
            Self::NameInvalid => "dialog.name_invalid",
            Self::NameTaken => "dialog.name_taken",
            Self::IconRequired => "dialog.icon_required",
            Self::Grid3NeedsItems => "dialog.grid3_needs_items",
            Self::ColumnsInvalid => "dialog.columns_invalid",
            Self::ShortcutTaken => "dialog.shortcut_taken",
        }
    }
}

/// Checks name, uniqueness and icon without validating layout fields.
pub fn validate_name_and_icon(group: &Group, icon: &IconChoice, store: &GroupStore, except_id: Option<&str>) -> Result<(), Invalid> {
    let name = group.group_name.trim();
    if name.is_empty() {
        return Err(Invalid::NameRequired);
    }
    if !is_valid_group_name(name) {
        return Err(Invalid::NameInvalid);
    }
    if !store.is_name_unique(name, except_id) {
        return Err(Invalid::NameTaken);
    }
    // 3x3 ızgara için öğe sayısı yetersizse yanıltıcı "simge seç" hatası yerine açık uyarı ver
    // Report a clear message when Grid 3x3 lacks enough items instead of the generic icon error
    if matches!(icon, IconChoice::Grid(n) if *n >= GRID3_EDGE && !grid_allowed(*n, group.path.len(), &embedded_app().icons)) {
        return Err(Invalid::Grid3NeedsItems);
    }
    if !icon.is_set(group.path.len()) {
        return Err(Invalid::IconRequired);
    }
    Ok(())
}

/// Checks a draft before anything is written; `except_id` is the group being edited.
pub fn validate(group: &Group, icon: &IconChoice, store: &GroupStore, except_id: Option<&str>) -> Result<(), Invalid> {
    validate_name_and_icon(group, icon, store, except_id)?;
    if group.group_col.is_some_and(|c| c < MIN_COLUMNS) {
        return Err(Invalid::ColumnsInvalid);
    }
    if group.shortcut().is_some_and(|s| store.shortcut_owner(s, except_id).is_some()) {
        return Err(Invalid::ShortcutTaken);
    }
    Ok(())
}
