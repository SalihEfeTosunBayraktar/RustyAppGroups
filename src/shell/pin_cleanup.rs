//! One-time cleanup of what the removed grayscale taskbar effect left behind (Q31): pinned shortcuts
//! still pointing at a `_bw.ico` / `_alt.ico` file, and those files next to the group icons.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use super::lnk::read_lnk;
use super::pinned::{args_match, point_icon, refresh_item, refresh_shell_icons, shortcuts_in, targets_exe};

/// A group known at startup: its name and regular (colour) icon.
pub struct PinGroup {
    pub name: String,
    pub icon: PathBuf,
}

fn has_suffix(name: &str, suffixes: &[String]) -> bool {
    let name = name.to_lowercase();
    suffixes.iter().any(|s| !s.is_empty() && name.ends_with(&s.to_lowercase()))
}

/// Our pins in `dir` (target is `exe_name`, arguments name a known group) with the group's icon.
fn own_pins<'a>(dir: &Path, exe_name: &str, groups: &'a [PinGroup]) -> Vec<(PathBuf, &'a PinGroup, String)> {
    shortcuts_in(dir)
        .into_iter()
        .filter_map(|lnk| {
            let info = read_lnk(&lnk).ok()?;
            let group = groups.iter().find(|g| args_match(&info.args, &g.name))?;
            targets_exe(&info.target, exe_name).then_some((lnk, group, info.icon_path))
        })
        .collect()
}

/// Leftover icon files next to the icons of `groups`, only inside `root` (the app's Groups folder).
fn leftover_files(groups: &[PinGroup], root: &Path, suffixes: &[String]) -> Vec<PathBuf> {
    let dirs: HashSet<&Path> = groups.iter().filter_map(|g| g.icon.parent()).filter(|d| d.starts_with(root)).collect();
    let files = dirs.into_iter().filter_map(|d| std::fs::read_dir(d).ok()).flatten().filter_map(|e| e.ok().map(|e| e.path()));
    files.filter(|f| f.file_name().is_some_and(|n| has_suffix(&n.to_string_lossy(), suffixes))).collect()
}

/// Points our pins away from leftover icons, deletes the leftover files no pin references any more and,
/// only when something was found, sends one global notification followed by one per pin of ours.
/// Returns how many pins were repointed plus files deleted (0 = nothing found, nothing sent).
pub fn cleanup_leftovers(dir: &Path, exe_name: &str, groups: &[PinGroup], root: &Path, suffixes: &[String]) -> usize {
    cleanup_with(dir, exe_name, groups, root, suffixes, &mut refresh_shell_icons, &mut refresh_item)
}

pub(super) fn cleanup_with(
    dir: &Path,
    exe_name: &str,
    groups: &[PinGroup],
    root: &Path,
    suffixes: &[String],
    flush: &mut dyn FnMut(),
    notify: &mut dyn FnMut(&Path),
) -> usize {
    let mut changed = 0;
    for (lnk, group, icon) in own_pins(dir, exe_name, groups) {
        let stale = Path::new(&icon).file_name().is_some_and(|n| has_suffix(&n.to_string_lossy(), suffixes));
        if !stale || !group.icon.is_file() {
            continue;
        }
        match point_icon(&lnk, &group.icon, &mut |_| {}) {
            Ok(true) => changed += 1,
            Ok(false) => {}
            Err(e) => crate::diagnostics::note(&format!("point pinned icon: {e}")),
        }
    }
    let used: HashSet<String> = shortcuts_in(dir).iter().filter_map(|l| read_lnk(l).ok()).map(|i| i.icon_path.to_lowercase()).collect();
    for file in leftover_files(groups, root, suffixes) {
        if !used.contains(&file.to_string_lossy().to_lowercase()) && std::fs::remove_file(&file).is_ok() {
            changed += 1;
        }
    }
    if changed > 0 {
        flush();
        own_pins(dir, exe_name, groups).iter().for_each(|(lnk, ..)| notify(lnk));
    }
    changed
}
