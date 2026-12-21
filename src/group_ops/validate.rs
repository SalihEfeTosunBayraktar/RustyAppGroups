//! Save validation (name, icon, uniqueness, columns), as AppGroup's editor checks it.

use super::icon_files::IconChoice;
use crate::import::rewrite::is_valid_group_name;
use crate::model::{Group, GroupStore};

const MIN_COLUMNS: i64 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Invalid {
    NameRequired,
    NameInvalid,
    NameTaken,
    IconRequired,
    ColumnsInvalid,
}

impl Invalid {
    /// Locale key of the message shown in the editor.
    pub fn locale_key(self) -> &'static str {
        match self {
            Self::NameRequired => "dialog.name_required",
            Self::NameInvalid => "dialog.name_invalid",
            Self::NameTaken => "dialog.name_taken",
            Self::IconRequired => "dialog.icon_required",
            Self::ColumnsInvalid => "dialog.columns_invalid",
        }
    }
}

/// Checks a draft before anything is written; `except_id` is the group being edited.
pub fn validate(group: &Group, icon: &IconChoice, store: &GroupStore, except_id: Option<&str>) -> Result<(), Invalid> {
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
    if !icon.is_set(group.path.len()) {
        return Err(Invalid::IconRequired);
    }
    if group.group_col.is_some_and(|c| c < MIN_COLUMNS) {
        return Err(Invalid::ColumnsInvalid);
    }
    Ok(())
}
