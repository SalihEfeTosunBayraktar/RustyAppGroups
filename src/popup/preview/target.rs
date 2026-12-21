//! What app a popup item launches: an exe path or a packaged app's AUMID (shortcuts resolved).

use std::path::Path;

use crate::popup::items::{is_exe, is_lnk};
use crate::shell::lnk::LnkInfo;

const APPS_FOLDER: &str = "shell:appsfolder\\";
const EXPLORER_EXE: &str = "explorer.exe";

/// The identity matched against running windows; both empty when nothing is known.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Target {
    pub exe: Option<String>,
    pub aumid: Option<String>,
}

impl Target {
    pub fn is_empty(&self) -> bool {
        self.exe.is_none() && self.aumid.is_none()
    }
}

/// AUMID of `shell:AppsFolder\<AUMID>`, case-insensitive prefix.
fn apps_folder_id(text: &str) -> Option<String> {
    let t = text.trim();
    let head = t.get(..APPS_FOLDER.len())?;
    head.eq_ignore_ascii_case(APPS_FOLDER).then(|| t[APPS_FOLDER.len()..].to_string()).filter(|id| !id.is_empty())
}

fn is_explorer(path: &str) -> bool {
    Path::new(path).file_name().is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case(EXPLORER_EXE))
}

/// Resolves item `path`; `read` reads a `.lnk` (COM on the calling thread).
pub fn of_path(path: &str, read: impl Fn(&Path) -> Option<LnkInfo>) -> Target {
    if let Some(aumid) = apps_folder_id(path) {
        return Target { exe: None, aumid: Some(aumid) };
    }
    if is_exe(path) {
        return Target { exe: Some(path.to_string()), aumid: None };
    }
    if !is_lnk(path) {
        return Target::default();
    }
    let Some(info) = read(Path::new(path)) else { return Target::default() };
    if let Some(aumid) = apps_folder_id(&info.args) {
        return Target { exe: None, aumid: Some(aumid) };
    }
    // explorer.exe with arguments opens a folder or an app, not "every Explorer window"
    let usable = is_exe(&info.target) && !(is_explorer(&info.target) && !info.args.trim().is_empty());
    Target { exe: usable.then_some(info.target), aumid: None }
}
