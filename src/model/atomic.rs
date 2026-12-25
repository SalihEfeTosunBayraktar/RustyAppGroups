use std::fs;
use std::io::Write;
use std::path::Path;

use crate::AppError;

/// Writes `bytes` to `<path><temp_suffix>` and renames over `path`, so readers never see a partial file.
pub fn write_atomic(path: &Path, temp_suffix: &str, bytes: &[u8]) -> Result<(), AppError> {
    let mut temp = path.as_os_str().to_owned();
    temp.push(temp_suffix);
    let temp = std::path::PathBuf::from(temp);
    let storage = |what: &str, e: std::io::Error| AppError::Storage(format!("{what} {}: {e}", path.display()));
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| storage("create dir for", e))?;
    }
    // Flushed to disk before the rename, so a power cut cannot leave an empty file behind
    let flushed = fs::File::create(&temp).and_then(|mut f| f.write_all(bytes).and_then(|()| f.sync_all()));
    flushed.map_err(|e| storage("write temp for", e))?;
    fs::rename(&temp, path).map_err(|e| {
        let _ = fs::remove_file(&temp);
        storage("rename onto", e)
    })
}
