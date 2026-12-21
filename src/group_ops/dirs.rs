//! Group folder layout: `Groups\<Name>\<Name>.lnk` and the hidden `Groups\<Name>\<Name>\` icon folder.

use std::path::{Path, PathBuf};

use windows::core::PCWSTR;
use windows::Win32::Storage::FileSystem::{GetFileAttributesW, SetFileAttributesW, FILE_ATTRIBUTE_HIDDEN, FILE_FLAGS_AND_ATTRIBUTES, INVALID_FILE_ATTRIBUTES};

use crate::AppError;

pub fn group_dir(groups_dir: &Path, name: &str) -> PathBuf {
    groups_dir.join(name)
}

pub fn hidden_dir(groups_dir: &Path, name: &str) -> PathBuf {
    groups_dir.join(name).join(name)
}

pub fn same_name(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

pub fn io_err(what: &str, path: &Path, e: std::io::Error) -> AppError {
    AppError::Storage(format!("{what} {}: {e}", path.display()))
}

pub fn create(dir: &Path) -> Result<(), AppError> {
    std::fs::create_dir_all(dir).map_err(|e| io_err("create", dir, e))
}

/// Adds the hidden attribute (AppGroup hides the per-group icon folder).
pub fn set_hidden(dir: &Path) {
    let wide: Vec<u16> = dir.to_string_lossy().encode_utf16().chain(std::iter::once(0)).collect();
    // SAFETY: NUL-terminated path that outlives both calls.
    unsafe {
        let attrs = GetFileAttributesW(PCWSTR(wide.as_ptr()));
        if attrs != INVALID_FILE_ATTRIBUTES {
            let _ = SetFileAttributesW(PCWSTR(wide.as_ptr()), FILE_FLAGS_AND_ATTRIBUTES(attrs) | FILE_ATTRIBUTE_HIDDEN);
        }
    }
}

#[cfg(test)]
pub fn is_hidden(path: &Path) -> bool {
    let wide: Vec<u16> = path.to_string_lossy().encode_utf16().chain(std::iter::once(0)).collect();
    // SAFETY: NUL-terminated path.
    let attrs = unsafe { GetFileAttributesW(PCWSTR(wide.as_ptr())) };
    attrs != INVALID_FILE_ATTRIBUTES && attrs & FILE_ATTRIBUTE_HIDDEN.0 != 0
}

/// Removes a directory tree, ignoring a missing one.
pub fn remove(dir: &Path) -> Result<(), AppError> {
    match std::fs::remove_dir_all(dir) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(io_err("remove", dir, e)),
        _ => Ok(()),
    }
}

/// Removes every sub-folder of `dir` other than `keep` (case-insensitive).
pub fn remove_other_subdirs(dir: &Path, keep: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    let keep = keep.to_string_lossy().to_lowercase();
    for path in entries.flatten().map(|e| e.path()).filter(|p| p.is_dir()) {
        if path.to_string_lossy().to_lowercase() != keep {
            let _ = std::fs::remove_dir_all(&path);
        }
    }
}

/// Copies `from` into `to`, replacing `old` with `new` in every file and folder name.
pub fn copy_renamed(from: &Path, to: &Path, old: &str, new: &str) -> Result<(), AppError> {
    create(to)?;
    let entries = std::fs::read_dir(from).map_err(|e| io_err("read", from, e))?;
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().replace(old, new);
        let (src, dst) = (entry.path(), to.join(name));
        if src.is_dir() {
            copy_renamed(&src, &dst, old, new)?;
        } else {
            std::fs::copy(&src, &dst).map_err(|e| io_err("copy", &src, e))?;
        }
    }
    Ok(())
}
