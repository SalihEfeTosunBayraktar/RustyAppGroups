//! A damaged data file is moved aside, so one bad byte cannot keep the resident from starting.

use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use crate::diagnostics::note;

const BAD_SUFFIX: &str = ".bad";

/// Renames `path` to `<path>.bad` when its text is not valid UTF-8 or `parses` rejects it; true if moved.
/// A missing or temporarily unreadable file is left alone.
pub fn set_aside_if_damaged(path: &Path, parses: impl Fn(&str) -> bool) -> bool {
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == ErrorKind::NotFound => return false,
        Err(e) => {
            note(&format!("read {}: {e}", path.display()));
            return false;
        }
    };
    if std::str::from_utf8(&bytes).is_ok_and(|text| parses(text.trim_start_matches('\u{feff}'))) {
        return false;
    }
    let mut bad = path.as_os_str().to_owned();
    bad.push(BAD_SUFFIX);
    note(&format!("{} is damaged; kept with {BAD_SUFFIX} added", path.file_name().unwrap_or_default().to_string_lossy()));
    fs::rename(path, &bad).is_ok()
}

#[cfg(test)]
#[path = "recover_tests.rs"]
mod recover_tests;
