//! Copies the `settings.json` values AppGroup and appgroup-rs both know.

use std::path::Path;

use serde_json::Value;

use super::storage_err;
use crate::model::Settings;
use crate::paths::DataPaths;
use crate::AppError;

/// Merges matching keys of `<source_root>\settings.json` into the destination settings and saves them.
/// Returns the names of the settings that were taken over.
pub fn import_settings(source_root: &Path, dst: &DataPaths) -> Result<Vec<String>, AppError> {
    let source_file = source_root.join(dst.settings_file().file_name().unwrap_or_default());
    let source = Settings::load(&source_file)?;
    let source_json = serde_json::to_value(&source).map_err(|e| storage_err("serialize source settings", e))?;
    let raw: Value = std::fs::read_to_string(&source_file)
        .ok()
        .and_then(|t| serde_json::from_str(t.trim_start_matches('\u{feff}')).ok())
        .unwrap_or(Value::Null);
    let mut target = serde_json::to_value(Settings::load(&dst.settings_file())?)
        .map_err(|e| storage_err("serialize settings", e))?;
    let mut taken = Vec::new();
    if let (Some(from), Some(to)) = (source_json.as_object(), target.as_object_mut()) {
        for (key, value) in from.iter().filter(|(k, _)| raw.get(k.as_str()).is_some()) {
            if to.contains_key(key) {
                to.insert(key.clone(), value.clone());
                taken.push(key.clone());
            }
        }
    }
    let merged: Settings = serde_json::from_value(target).map_err(|e| storage_err("merge settings", e))?;
    merged.save(&dst.settings_file(), dst.temp_suffix())?;
    Ok(taken)
}
