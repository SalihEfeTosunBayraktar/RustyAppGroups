//! Keeps items working after an update moves their exe: a missing path is re-resolved (newest
//! versioned sibling, stored Start menu shortcut, any Start menu shortcut to the same exe name,
//! registered AUMID) and the stored path is updated silently.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use super::drop_items::app_shortcut;
use super::start_menu::{aumid_registered, find_by_exe_name, from_stored_lnk};
use super::versioned::newest_sibling;
use crate::config::{embedded_app, HealConfig};
use crate::diagnostics::note;
use crate::model::{AppIdentity, Group, GroupStore};
use crate::paths::DataPaths;
use crate::shell::com::ComGuard;

/// Where resolution looks.
#[derive(Debug, Clone)]
pub struct HealEnv {
    pub start_menus: Vec<PathBuf>,
    /// `StartAppShortcuts`, for AUMID items; `None` skips the AUMID fallback.
    pub apps_dir: Option<PathBuf>,
    pub version_depth: usize,
    pub scan_depth: usize,
}

impl HealEnv {
    /// The user's and the machine's Start menu.
    pub fn system(cfg: &HealConfig, apps_dir: Option<PathBuf>) -> Self {
        let start_menus = cfg
            .start_menu_roots
            .iter()
            .filter_map(std::env::var_os)
            .map(|root| PathBuf::from(root).join(&cfg.start_menu_subdir))
            .collect();
        Self { start_menus, apps_dir, version_depth: cfg.version_depth, scan_depth: cfg.start_menu_depth }
    }
}

/// A drive path (`C:\...`) that no longer exists. URLs, `shell:` names and UNC paths never count,
/// so an offline share cannot stall a popup.
pub fn is_missing_local(path: &str) -> bool {
    let b = path.as_bytes();
    let drive = b.len() > 2 && b[0].is_ascii_alphabetic() && b[1] == b':' && (b[2] == b'\\' || b[2] == b'/');
    drive && !Path::new(path).exists()
}

/// A new path for the missing `path`, or `None` when the app cannot be found.
pub fn resolve(path: &str, identity: Option<&AppIdentity>, env: &HealEnv) -> Option<String> {
    let missing = Path::new(path);
    let exe_name = missing.file_name()?.to_string_lossy().into_owned();
    let found = newest_sibling(missing, env.version_depth)
        .or_else(|| identity.and_then(|i| i.lnk.as_deref()).and_then(|l| from_stored_lnk(Path::new(l), &exe_name)))
        .or_else(|| find_by_exe_name(&env.start_menus, env.scan_depth, &exe_name))
        .or_else(|| aumid_item(identity?.aumid.as_deref()?, &exe_name, env));
    found.map(|p| p.to_string_lossy().into_owned())
}

fn aumid_item(aumid: &str, exe_name: &str, env: &HealEnv) -> Option<PathBuf> {
    let dir = env.apps_dir.as_deref()?;
    let name = Path::new(exe_name).file_stem()?.to_string_lossy().into_owned();
    aumid_registered(aumid).then(|| app_shortcut(dir, aumid, &name).ok()).flatten()
}

/// Result of healing one group.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct HealReport {
    pub changed: bool,
    /// Missing paths that could not be resolved.
    pub missing: Vec<String>,
}

/// Replaces missing item paths in place, keeping item order and data.
pub fn heal_group(group: &mut Group, env: &HealEnv) -> HealReport {
    let mut report = HealReport::default();
    for index in 0..group.path.len() {
        let Some((path, data)) = group.path.get_index(index) else { continue };
        if !is_missing_local(path) {
            continue;
        }
        let resolved = resolve(path, data.identity().as_ref(), env);
        let path = path.clone();
        let fresh = resolved.filter(|new| !group.path.keys().any(|k| k.eq_ignore_ascii_case(new)));
        match fresh.map(|new| group.path.replace_index(index, new)) {
            Some(Ok(_)) => report.changed = true,
            _ => report.missing.push(path),
        }
    }
    report
}

/// Paths this process already failed to resolve; not searched again until restart.
static UNRESOLVED: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Heals group `name` in `appgroups.json` and saves it when a path changed.
pub fn heal_saved(paths: &DataPaths, name: &str) {
    let Ok(mut store) = GroupStore::load(&paths.groups_file()) else { return };
    let Some(id) = store.find_by_name(name).map(|(id, _)| id.clone()) else { return };
    let Some(group) = store.groups.get_mut(&id) else { return };
    let known = UNRESOLVED.lock().map(|u| u.clone()).unwrap_or_default();
    if group.path.keys().all(|k| !is_missing_local(k) || known.contains(k)) {
        return;
    }
    let report = heal_group(group, &HealEnv::system(&embedded_app().heal, Some(paths.start_shortcuts_dir())));
    if !report.missing.is_empty() {
        note(&format!("items not found: {}", report.missing.len()));
    }
    if let Ok(mut u) = UNRESOLVED.lock() {
        u.extend(report.missing.into_iter().filter(|m| !known.contains(m)));
    }
    if report.changed {
        if let Err(e) = store.save(&paths.groups_file(), paths.temp_suffix()) {
            note(&format!("heal save: {e}"));
        }
    }
}

/// Runs `heal_saved` off the UI thread when a popup opens, so a Start menu search never delays it;
/// the launch itself falls back through `resolve_for_launch`.
pub fn heal_in_background(paths: DataPaths, name: String) {
    std::thread::spawn(move || {
        let _com = ComGuard::new();
        heal_saved(&paths, &name);
    });
}

/// A replacement for a missing `path` at launch time (no stored identity at hand).
pub fn resolve_for_launch(path: &str) -> Option<String> {
    if !is_missing_local(path) {
        return None;
    }
    resolve(path, None, &HealEnv::system(&embedded_app().heal, None))
}
