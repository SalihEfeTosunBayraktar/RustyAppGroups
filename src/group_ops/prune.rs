//! Start-menu app shortcuts that no group references any more are deleted at start.

use std::path::{Path, PathBuf};

use crate::model::GroupStore;
use crate::paths::DataPaths;

const LNK_EXT: &str = "lnk";

fn same(a: &Path, b: &str) -> bool {
    a.to_string_lossy().eq_ignore_ascii_case(b)
}

/// Removes unreferenced `.lnk` files of `StartAppShortcuts`; returns the removed paths.
pub fn prune_start_shortcuts(paths: &DataPaths, store: &GroupStore) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(paths.start_shortcuts_dir()) else { return Vec::new() };
    let used = |file: &Path| store.groups.values().any(|g| g.path.keys().any(|k| same(file, k)));
    let stale = entries.flatten().map(|e| e.path()).filter(|p| {
        p.extension().is_some_and(|e| e.eq_ignore_ascii_case(LNK_EXT)) && !used(p)
    });
    stale.filter(|p| std::fs::remove_file(p).is_ok()).collect()
}
