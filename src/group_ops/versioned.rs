//! Finds the newest versioned sibling of a missing exe: Squirrel `app-1.0.9` folders, versioned
//! Program Files folders (`jdk-17.0.2`) and MSIX package folders (`Foo_1.2.3.0_x64__id`).

use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// A folder name split around its first dotted version (`app-` / `1.0.9` / ``).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VersionName {
    pub prefix: String,
    pub version: Vec<u64>,
    pub suffix: String,
}

impl VersionName {
    /// `None` when the name holds no digit run with at least one dot (`Python312` is not versioned).
    pub fn parse(name: &str) -> Option<Self> {
        let bytes = name.as_bytes();
        let mut start = 0;
        while start < bytes.len() {
            if !bytes[start].is_ascii_digit() {
                start += 1;
                continue;
            }
            let end = dotted_end(bytes, start);
            let span = &name[start..end];
            if span.contains('.') {
                let version = span.split('.').filter_map(|p| p.parse().ok()).collect();
                return Some(Self { prefix: name[..start].to_lowercase(), version, suffix: name[end..].to_lowercase() });
            }
            start = end;
        }
        None
    }

    fn same_family(&self, other: &Self) -> bool {
        self.prefix == other.prefix && self.suffix == other.suffix
    }
}

/// End of `[0-9]+(\.[0-9]+)*` starting at `start`.
fn dotted_end(bytes: &[u8], start: usize) -> usize {
    let digits = |mut i: usize| {
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
        i
    };
    let mut end = digits(start);
    while end + 1 < bytes.len() && bytes[end] == b'.' && bytes[end + 1].is_ascii_digit() {
        end = digits(end + 1);
    }
    end
}

/// The newest existing `<sibling>\<rest>` for the first versioned ancestor (within `depth` levels)
/// of `missing` that has one.
pub fn newest_sibling(missing: &Path, depth: usize) -> Option<PathBuf> {
    let mut rest: Vec<OsString> = vec![missing.file_name()?.to_os_string()];
    let mut dir = missing.parent();
    for _ in 0..depth {
        let current = dir?;
        let name = current.file_name()?.to_string_lossy().into_owned();
        if let (Some(wanted), Some(parent)) = (VersionName::parse(&name), current.parent()) {
            if let Some(found) = best_in(parent, &wanted, &rest) {
                return Some(found);
            }
        }
        rest.insert(0, OsString::from(name));
        dir = current.parent();
    }
    None
}

fn best_in(parent: &Path, wanted: &VersionName, rest: &[OsString]) -> Option<PathBuf> {
    let entries = std::fs::read_dir(parent).ok()?;
    let mut best: Option<(Vec<u64>, PathBuf)> = None;
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let Some(found) = VersionName::parse(&name).filter(|v| v.same_family(wanted)) else { continue };
        let candidate = rest.iter().fold(entry.path(), |p, part| p.join(part));
        if candidate.is_file() && best.as_ref().is_none_or(|(v, _)| found.version > *v) {
            best = Some((found.version, candidate));
        }
    }
    best.map(|(_, path)| path)
}
