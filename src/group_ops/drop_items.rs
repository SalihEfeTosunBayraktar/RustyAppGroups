//! Turns files and shell items dropped on (or picked in) the editor into item paths.

use std::path::{Path, PathBuf};

use crate::config::embedded_app;
use crate::popup::items::subgroup_name;
use crate::shell::com::ComGuard;
use crate::shell::lnk::read_lnk;
use crate::shell::lnk_write::{write_lnk, LnkSpec};
use crate::AppError;

/// Item kinds the editor accepts (AppGroup's file picker filter).
pub const ITEM_EXTS: [&str; 3] = ["exe", "url", "lnk"];
const LNK_EXT: &str = "lnk";
pub(crate) const APPS_FOLDER: &str = "shell:AppsFolder\\";
const INVALID_FILE_CHARS: &[char] = &['\\', '/', ':', '*', '?', '"', '<', '>', '|'];
const REPLACEMENT: char = '_';

/// What a drop delivered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Dropped {
    File(PathBuf),
    /// A packaged / Start menu app without a file (`shell:AppsFolder` item).
    App { aumid: String, name: String },
}

fn ext_of(path: &Path) -> String {
    path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}

pub fn is_item_file(path: &Path) -> bool {
    path.is_file() && ITEM_EXTS.contains(&ext_of(path).as_str())
}

/// A group shortcut (description ends with the AppGroup suffix) becomes a subgroup pointing at our
/// own `Groups\X\X.lnk`, wherever the dropped copy lived (no temp copies, unlike upstream DragTemp).
pub fn resolve_file(path: &Path, groups_dir: &Path) -> Option<String> {
    if !is_item_file(path) {
        return None;
    }
    if ext_of(path) == LNK_EXT {
        let _com = ComGuard::new();
        let suffix = &embedded_app().app.group_shortcut_suffix;
        if let Some(name) = read_lnk(path).ok().and_then(|i| subgroup_name(&i.description, suffix)) {
            let canonical = groups_dir.join(&name).join(format!("{name}.{LNK_EXT}"));
            if canonical.is_file() {
                return Some(canonical.to_string_lossy().into_owned());
            }
        }
    }
    Some(path.to_string_lossy().into_owned())
}

pub fn safe_file_name(name: &str) -> String {
    let cleaned: String = name.chars().map(|c| if INVALID_FILE_CHARS.contains(&c) || c.is_control() { REPLACEMENT } else { c }).collect();
    let trimmed = cleaned.trim().trim_end_matches('.').to_string();
    if trimmed.is_empty() { REPLACEMENT.to_string() } else { trimmed }
}

/// `StartAppShortcuts\<name>.lnk` running `explorer.exe shell:AppsFolder\<AUMID>` (reused when present).
pub fn app_shortcut(start_dir: &Path, aumid: &str, name: &str) -> Result<PathBuf, AppError> {
    std::fs::create_dir_all(start_dir).map_err(|e| AppError::Storage(format!("create {}: {e}", start_dir.display())))?;
    let lnk = start_dir.join(format!("{}.{LNK_EXT}", safe_file_name(name)));
    if lnk.is_file() {
        return Ok(lnk);
    }
    let spec = LnkSpec {
        target: embedded_app().launch.explorer_exe.clone(),
        args: format!("{APPS_FOLDER}{aumid}"),
        description: name.to_string(),
        ..LnkSpec::default()
    };
    write_lnk(&lnk, &spec).map_err(|e| AppError::Storage(format!("write {}: {e}", lnk.display())))?;
    Ok(lnk)
}

/// Item paths for everything usable in `dropped`, in order, skipping duplicates.
pub fn resolve_all(dropped: &[Dropped], groups_dir: &Path, start_dir: &Path) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for item in dropped {
        let path = match item {
            Dropped::File(p) => resolve_file(p, groups_dir),
            Dropped::App { aumid, name } => app_shortcut(start_dir, aumid, name).ok().map(|p| p.to_string_lossy().into_owned()),
        };
        if let Some(p) = path.filter(|p| !out.iter().any(|o| o.eq_ignore_ascii_case(p))) {
            out.push(p);
        }
    }
    out
}
