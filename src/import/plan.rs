use std::path::PathBuf;

use crate::model::Group;
use crate::paths::DataPaths;

/// Where an asset's bytes come from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AssetSource {
    /// A file inside a zip archive (`entry` keeps the archive's own spelling).
    Zip { archive: PathBuf, entry: String },
    File(PathBuf),
}

/// One file to place under the data directory when the group is imported.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asset {
    pub from: AssetSource,
    pub to: PathBuf,
}

/// A group ready to import: `group` already points into the destination data directory.
#[derive(Debug, Clone)]
pub struct PlannedGroup {
    pub name: String,
    pub item_count: usize,
    /// Image the preview dialog can show (read with `import::read_asset`).
    pub icon_preview: Option<AssetSource>,
    /// A group with the same name (case-insensitive) already exists and would be replaced.
    pub exists_already: bool,
    /// Item paths that do not exist on this machine; the caller decides whether to drop them.
    pub missing_paths: Vec<String>,
    pub group: Group,
    pub assets: Vec<Asset>,
    /// Shrink `groupCol` to the remaining item count even when nothing was dropped.
    pub clamp_columns: bool,
    /// Icon the recreated group shortcut should use (`None`: no shortcut is written).
    pub shortcut_icon: Option<PathBuf>,
}

/// Result of `preview_*`: nothing has been written yet.
#[derive(Debug, Clone, Default)]
pub struct ImportPlan {
    pub groups: Vec<PlannedGroup>,
    /// Source group names that cannot be imported (empty or not a valid folder name).
    pub rejected: Vec<String>,
}

impl ImportPlan {
    /// Every group name, for "import all".
    pub fn all_names(&self) -> Vec<String> {
        self.groups.iter().map(|g| g.name.clone()).collect()
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct ImportOptions {
    /// Remove items listed in `missing_paths` (the user confirmed).
    pub drop_missing: bool,
}

/// Destination of an import: the data directory and the exe the group shortcuts launch.
#[derive(Debug, Clone)]
pub struct ImportContext {
    pub paths: DataPaths,
    pub exe: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportedGroup {
    pub name: String,
    pub key: String,
    pub overwritten: bool,
    pub dropped_paths: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct ImportReport {
    pub imported: Vec<ImportedGroup>,
    /// Non-fatal problems (asset copy failed, shortcut not written).
    pub warnings: Vec<String>,
}
