//! Start menu shortcuts and registered AppsFolder apps as fallbacks for a moved exe.

use std::path::{Path, PathBuf};

use windows::core::PCWSTR;
use windows::Win32::UI::Shell::{IShellItem, SHCreateItemFromParsingName};

use crate::shell::com::ComGuard;
use crate::shell::lnk::read_lnk;

const LNK_EXT: &str = "lnk";
const APPS_FOLDER: &str = "shell:AppsFolder\\";

fn file_name_lower(path: &Path) -> Option<String> {
    path.file_name().map(|n| n.to_string_lossy().to_lowercase())
}

fn lnk_files(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() && depth > 0 {
            lnk_files(&path, depth - 1, out);
        } else if path.extension().is_some_and(|e| e.eq_ignore_ascii_case(LNK_EXT)) {
            out.push(path);
        }
    }
}

/// The existing target of a Start menu shortcut whose target file is named like `exe_name`.
pub fn find_by_exe_name(roots: &[PathBuf], depth: usize, exe_name: &str) -> Option<PathBuf> {
    let wanted = exe_name.to_lowercase();
    let mut links = Vec::new();
    roots.iter().for_each(|r| lnk_files(r, depth, &mut links));
    let _com = ComGuard::new();
    links.iter().find_map(|lnk| {
        let target = PathBuf::from(read_lnk(lnk).ok()?.target);
        (file_name_lower(&target).as_deref() == Some(wanted.as_str()) && target.is_file()).then_some(target)
    })
}

/// A stored Start menu shortcut: its target when it is the same exe, else the shortcut itself
/// (launcher stubs such as Squirrel's `Update.exe --processStart App.exe`).
pub fn from_stored_lnk(lnk: &Path, exe_name: &str) -> Option<PathBuf> {
    if !lnk.is_file() {
        return None;
    }
    let _com = ComGuard::new();
    let target = read_lnk(lnk).ok().map(|i| PathBuf::from(i.target));
    match target {
        Some(t) if t.is_file() && file_name_lower(&t).as_deref() == Some(exe_name.to_lowercase().as_str()) => Some(t),
        _ => Some(lnk.to_path_buf()),
    }
}

/// True when `shell:AppsFolder\<aumid>` names an installed app.
pub fn aumid_registered(aumid: &str) -> bool {
    let wide: Vec<u16> = format!("{APPS_FOLDER}{aumid}").encode_utf16().chain([0]).collect();
    let _com = ComGuard::new();
    // SAFETY: The parsing name is a live, null-terminated buffer.
    unsafe { SHCreateItemFromParsingName::<_, _, IShellItem>(PCWSTR(wide.as_ptr()), None).is_ok() }
}

/// Start menu shortcuts that launch `exe` (for the identity of a newly added item).
pub fn shortcut_for_exe(roots: &[PathBuf], depth: usize, exe: &Path) -> Option<PathBuf> {
    let mut links = Vec::new();
    roots.iter().for_each(|r| lnk_files(r, depth, &mut links));
    let _com = ComGuard::new();
    let exe = exe.to_string_lossy();
    links.into_iter().find(|lnk| read_lnk(lnk).is_ok_and(|i| i.target.eq_ignore_ascii_case(&exe)))
}
