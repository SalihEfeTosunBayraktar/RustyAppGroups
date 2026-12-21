//! Group operations behind the main window and the editor: save, delete, duplicate, reorder,
//! taskbar sync and drop resolution. Everything works on a `DataPaths` so tests use temp dirs.

mod dirs;
pub mod drop_items;
pub mod heal;
pub mod icon_files;
pub mod prune;
pub mod rename_apps;
pub mod save;
pub mod start_menu;
pub mod store_ops;
pub mod taskbar;
pub mod validate;
pub mod versioned;

#[cfg(test)]
mod heal_tests;
#[cfg(test)]
mod ops_tests;
#[cfg(test)]
mod rename_apps_tests;
#[cfg(test)]
mod save_tests;

use std::path::PathBuf;

use crate::paths::DataPaths;

pub use icon_files::IconChoice;
pub use save::{regenerate_group_icon, save_group, GroupDraft, SaveError, SaveOutcome};
pub use validate::Invalid;

/// Jump list task titles in the active language.
#[derive(Debug, Clone)]
pub struct JumpTitles {
    pub edit: String,
    pub launch_all: String,
}

/// Where operations write and which shell integrations they touch.
#[derive(Debug, Clone)]
pub struct OpsContext {
    pub paths: DataPaths,
    /// The exe that group shortcuts launch.
    pub exe: PathBuf,
    /// `User Pinned\TaskBar`; `None` leaves pinned shortcuts alone (tests).
    pub pinned_dir: Option<PathBuf>,
    /// `None` skips jump lists (tests).
    pub jump_titles: Option<JumpTitles>,
    /// Appended to a duplicated group's name (" - Copy").
    pub copy_suffix: String,
}

impl OpsContext {
    /// Context for tests: no pinned shortcuts, no jump lists.
    pub fn isolated(paths: DataPaths, exe: PathBuf, copy_suffix: &str) -> Self {
        Self { paths, exe, pinned_dir: None, jump_titles: None, copy_suffix: copy_suffix.to_string() }
    }
}
