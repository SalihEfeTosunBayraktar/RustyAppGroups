use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use crate::AppError;

const KEY_SEPARATOR: char = '|';
const NAME_SEPARATOR: char = '_';
const PNG_EXT: &str = "png";
const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;
/// 100 ns ticks between 0001-01-01 and 1970-01-01 (matches .NET `DateTime.Ticks`).
const EPOCH_TICKS: u64 = 621_355_968_000_000_000;
const TICKS_PER_SEC: u64 = 10_000_000;

/// FNV-1a 64-bit hash, rendered as 16 lowercase hex digits.
pub fn hash_hex(text: &str) -> String {
    let h = text.bytes().fold(FNV_OFFSET, |h, b| (h ^ u64::from(b)).wrapping_mul(FNV_PRIME));
    format!("{h:016x}")
}

/// `path|lastWriteTicks|size`; folders use size 0. None when the item does not exist.
pub fn cache_key(path: &Path) -> Option<String> {
    let meta = std::fs::metadata(path).ok()?;
    let since = meta.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;
    let ticks = EPOCH_TICKS + since.as_secs() * TICKS_PER_SEC + u64::from(since.subsec_nanos() / 100);
    let size = if meta.is_dir() { 0 } else { meta.len() };
    Some(format!("{}{KEY_SEPARATOR}{ticks}{KEY_SEPARATOR}{size}", path.display()))
}

/// `<stem>_<16 hex hash of key>.png` inside `dir`.
pub fn png_path(dir: &Path, source: &Path, key: &str) -> PathBuf {
    let stem = source.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let stem: String = stem.chars().map(|c| if c.is_alphanumeric() || c == '-' { c } else { NAME_SEPARATOR }).collect();
    dir.join(format!("{stem}{NAME_SEPARATOR}{}.{PNG_EXT}", hash_hex(key)))
}

/// Persistent `key -> png path` map (`icon_cache.json`).
#[derive(Debug, Default)]
pub struct CacheIndex {
    entries: BTreeMap<String, String>,
}

impl CacheIndex {
    /// Loads the index, dropping entries whose PNG is gone; a bad file yields an empty index.
    pub fn load(file: &Path) -> Self {
        let parsed: BTreeMap<String, String> = std::fs::read_to_string(file)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        let entries = parsed.into_iter().filter(|(_, png)| Path::new(png).is_file()).collect();
        Self { entries }
    }

    pub fn get(&self, key: &str) -> Option<PathBuf> {
        self.entries.get(key).map(PathBuf::from).filter(|p| p.is_file())
    }

    pub fn insert(&mut self, key: String, png: &Path) {
        self.entries.insert(key, png.to_string_lossy().into_owned());
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn save(&self, file: &Path, tmp_suffix: &str) -> Result<(), AppError> {
        let text = serde_json::to_string_pretty(&self.entries).map_err(|e| AppError::Storage(e.to_string()))?;
        let mut tmp = file.as_os_str().to_owned();
        tmp.push(tmp_suffix);
        let tmp = PathBuf::from(tmp);
        std::fs::write(&tmp, text).map_err(|e| AppError::Storage(format!("write {}: {e}", tmp.display())))?;
        std::fs::rename(&tmp, file).map_err(|e| AppError::Storage(format!("rename {}: {e}", file.display())))
    }
}
