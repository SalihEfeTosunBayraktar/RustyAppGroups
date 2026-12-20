//! Path helpers shared by the import sources.

use std::path::{Path, PathBuf};

use indexmap::IndexMap;

use crate::model::{Group, PathData};

const SHELL_PREFIX: &str = "shell:";
const INVALID_NAME_CHARS: &[char] = &['\\', '/', ':', '*', '?', '"', '<', '>', '|'];
const LNK_EXT: &str = "lnk";
const GROUPS_SEGMENT: &str = "groups";

/// A group name is also a folder name, so it must be a plain file name.
pub fn is_valid_group_name(name: &str) -> bool {
    let trimmed = name.trim();
    !trimmed.is_empty()
        && trimmed == name
        && !name.ends_with('.')
        && !name.contains(INVALID_NAME_CHARS)
        && !name.chars().any(char::is_control)
}

/// Item keys can be `shell:` URIs, which are never missing files.
pub fn is_missing(key: &str) -> bool {
    !key.starts_with(SHELL_PREFIX) && !Path::new(key).exists()
}

/// `path` re-rooted from `from` to `to`, or `None` when `path` is not inside `from` (case-insensitive).
pub fn rebase(path: &str, from: &Path, to: &Path) -> Option<PathBuf> {
    let (p, f) = (Path::new(path), from);
    let mut pc = p.components();
    for fc in f.components() {
        let pc_next = pc.next()?;
        if !pc_next.as_os_str().eq_ignore_ascii_case(fc.as_os_str()) {
            return None;
        }
    }
    Some(pc.fold(to.to_path_buf(), |acc, c| acc.join(c.as_os_str())))
}

/// `<anything>\Groups\<X>\<X>.lnk` (a subgroup item) re-rooted to `groups_dir\<X>\<X>.lnk`.
pub fn rebase_group_link(key: &str, groups_dir: &Path) -> Option<PathBuf> {
    let path = Path::new(key);
    if !path.extension()?.eq_ignore_ascii_case(LNK_EXT) {
        return None;
    }
    let folder = path.parent()?;
    let stem = path.file_stem()?;
    let grand = folder.parent()?;
    let named_like_stem = folder.file_name()?.eq_ignore_ascii_case(stem);
    let in_groups = grand.file_name()?.eq_ignore_ascii_case(GROUPS_SEGMENT);
    let file_name = path.file_name()?;
    (named_like_stem && in_groups).then(|| groups_dir.join(stem).join(file_name))
}

/// Rebuilds `group.path` with `rename` applied to each key, keeping order and values.
pub fn rewrite_keys(group: &mut Group, rename: impl Fn(&str) -> Option<String>) {
    let old = std::mem::take(&mut group.path);
    group.path = old
        .into_iter()
        .map(|(key, data)| (rename(&key).unwrap_or(key), data))
        .collect::<IndexMap<String, PathData>>();
}

/// Item keys that do not exist on this machine, ignoring keys under `local_dirs` (created by the import).
pub fn missing_paths(group: &Group, local_dirs: &[PathBuf]) -> Vec<String> {
    group
        .path
        .keys()
        .filter(|k| !local_dirs.iter().any(|dir| Path::new(k).starts_with(dir)) && is_missing(k))
        .cloned()
        .collect()
}

pub fn path_text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

#[cfg(test)]
#[path = "rewrite_tests.rs"]
mod rewrite_tests;
