//! Builds the import plan for a source and extracts preview images for the dialog.

use std::path::{Path, PathBuf};

use crate::backup::preview_agz;
use crate::forms::ImportSource;
use crate::import::appgroup::preview_appgroup;
use crate::import::taskbargroups::{preview_taskbargroups, resolve_config_dir};
use crate::import::{read_asset, AssetSource, ImportPlan};
use crate::paths::DataPaths;
use crate::AppError;

pub fn load_plan(source: &ImportSource, paths: &DataPaths) -> Result<ImportPlan, AppError> {
    match source {
        ImportSource::Agz(file) => preview_agz(file, paths),
        ImportSource::TaskbarGroups(root) => preview_taskbargroups(&resolve_config_dir(root)?, paths),
        ImportSource::AppGroup(root) => preview_appgroup(root, paths),
    }
}

/// A file path for each preview image; archive entries are written to `dir` first.
pub fn preview_files(plan: &ImportPlan, dir: &Path) -> Vec<Option<String>> {
    plan.groups
        .iter()
        .enumerate()
        .map(|(i, g)| match g.icon_preview.as_ref()? {
            AssetSource::File(path) => Some(path.to_string_lossy().into_owned()),
            zip @ AssetSource::Zip { entry, .. } => extract(zip, entry, i, dir).map(|p| p.to_string_lossy().into_owned()),
        })
        .collect()
}

fn extract(source: &AssetSource, entry: &str, index: usize, dir: &Path) -> Option<PathBuf> {
    let ext = Path::new(entry).extension()?.to_string_lossy().into_owned();
    let bytes = read_asset(source).ok()?;
    std::fs::create_dir_all(dir).ok()?;
    let file = dir.join(format!("{index}.{ext}"));
    std::fs::write(&file, bytes).ok()?;
    Some(file)
}
