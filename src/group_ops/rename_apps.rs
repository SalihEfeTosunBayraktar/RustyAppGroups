//! Packaged-app shortcuts made before names came from the app (a window title like a chat name)
//! are renamed to the app's display name once; item data and order are kept.

use std::path::{Path, PathBuf};

use super::drop_items::{safe_file_name, APPS_FOLDER};
use crate::model::GroupStore;
use crate::paths::DataPaths;
use crate::running::names;
use crate::shell::com::ComGuard;
use crate::shell::lnk::read_lnk;

const LNK_EXT: &str = "lnk";

/// The AUMID a `StartAppShortcuts` file launches; `None` for anything else.
fn aumid_of(lnk: &Path) -> Option<String> {
    let args = read_lnk(lnk).ok()?.args;
    args.get(..APPS_FOLDER.len()).filter(|p| p.eq_ignore_ascii_case(APPS_FOLDER)).map(|_| args[APPS_FOLDER.len()..].to_string())
}

/// The file for display name `stem`: free, or already launching `aumid`; ` (2)`, ` (3)`... on a clash.
fn free_target(dir: &Path, stem: &str, aumid: &str, current: &Path) -> PathBuf {
    let mut n = 1;
    loop {
        let name = if n == 1 { stem.to_string() } else { format!("{stem} ({n})") };
        let target = dir.join(format!("{name}.{LNK_EXT}"));
        let same = target.to_string_lossy().eq_ignore_ascii_case(&current.to_string_lossy());
        if same || !target.exists() || aumid_of(&target).as_deref() == Some(aumid) {
            return target;
        }
        n += 1;
    }
}

/// New path for the shortcut `key`, or `None` when it needs no rename.
fn renamed(dir: &Path, key: &str, name_of: &dyn Fn(&str) -> Option<String>) -> Option<PathBuf> {
    let file = Path::new(key);
    let is_ours = file.parent().is_some_and(|p| p.to_string_lossy().eq_ignore_ascii_case(&dir.to_string_lossy()));
    if !is_ours || !file.is_file() {
        return None;
    }
    let aumid = aumid_of(file)?;
    let stem = safe_file_name(&name_of(&aumid)?);
    let target = free_target(dir, &stem, &aumid, file);
    let unchanged = target.to_string_lossy().eq_ignore_ascii_case(key);
    (!unchanged && (target.exists() || std::fs::rename(file, &target).is_ok())).then_some(target)
}

/// Renames mismatched shortcuts and rewrites the item keys; true when `store` changed.
pub fn migrate_names(paths: &DataPaths, store: &mut GroupStore, name_of: &dyn Fn(&str) -> Option<String>) -> bool {
    let dir = paths.start_shortcuts_dir();
    let mut moved: Vec<(String, String)> = Vec::new();
    for key in store.groups.values().flat_map(|g| g.path.keys()) {
        if moved.iter().any(|(old, _)| old.eq_ignore_ascii_case(key)) {
            continue;
        }
        if let Some(new) = renamed(&dir, key, name_of) {
            moved.push((key.clone(), new.to_string_lossy().into_owned()));
        }
    }
    for group in store.groups.values_mut() {
        let items = std::mem::take(&mut group.path);
        let new_key = |k: String| moved.iter().find(|(old, _)| old.eq_ignore_ascii_case(&k)).map_or(k, |(_, new)| new.clone());
        group.path = items.into_iter().map(|(k, v)| (new_key(k), v)).collect();
    }
    !moved.is_empty()
}

/// Startup entry: migrates `appgroups.json` in place using the system's app names.
pub fn migrate_saved(paths: &DataPaths) {
    let Ok(mut store) = GroupStore::load(&paths.groups_file()) else { return };
    let _com = ComGuard::new();
    if migrate_names(paths, &mut store, &names::of_aumid) {
        if let Err(e) = store.save(&paths.groups_file(), paths.temp_suffix()) {
            crate::diagnostics::note(&format!("rename apps save: {e}"));
        }
    }
}
