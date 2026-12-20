//! One-time import from an existing AppGroup data directory. The source is only ever read.

use std::path::{Path, PathBuf};

use super::plan::{Asset, AssetSource, ImportPlan, PlannedGroup};
use super::rewrite::{is_valid_group_name, missing_paths, path_text, rebase};
use crate::config::embedded_app;
use crate::model::{Group, GroupStore};
use crate::paths::DataPaths;
use crate::AppError;

const LOCAL_APPDATA_VAR: &str = "LOCALAPPDATA";
const LNK_EXT: &str = "lnk";

/// `%LOCALAPPDATA%\AppGroup`, where the original app keeps its data.
pub fn default_appgroup_dir() -> Option<PathBuf> {
    let base = std::env::var_os(LOCAL_APPDATA_VAR)?;
    Some(PathBuf::from(base).join(&embedded_app().app.upstream_data_dir_name))
}

fn source_paths(root: &Path) -> DataPaths {
    DataPaths::new(root, embedded_app().paths.clone())
}

fn files_under(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(read) = std::fs::read_dir(dir) else { return };
    for path in read.flatten().map(|e| e.path()) {
        if path.is_dir() {
            files_under(&path, out);
        } else if !path.extension().is_some_and(|e| e.eq_ignore_ascii_case(LNK_EXT)) {
            out.push(path);
        }
    }
}

/// Maps paths inside the source data dir to the destination and records the files to copy.
/// The JSON stores absolute paths of the machine/folder it was written in, so `roots` lists every
/// spelling of the source data dir (the folder read now plus roots inferred from group icons).
struct Mapper<'a> {
    roots: Vec<PathBuf>,
    src_root: PathBuf,
    dst: &'a DataPaths,
    assets: Vec<Asset>,
}

impl Mapper<'_> {
    fn claim(&mut self, text: &str, copy: bool) -> Option<String> {
        let (to, from) = self.roots.iter().find_map(|root| {
            Some((rebase(text, root, self.dst.root())?, rebase(text, root, &self.src_root)?))
        })?;
        if copy && from.is_file() {
            self.assets.push(Asset { from: AssetSource::File(from), to: to.clone() });
        }
        Some(path_text(&to))
    }

    /// Group shortcuts are recreated, never copied; everything else inside the data dir is.
    fn item_key(&mut self, key: &str) -> Option<String> {
        let groups = &embedded_app().paths.groups_dir;
        let is_group_link = self.roots.iter().any(|r| rebase(key, &r.join(groups), &self.dst.groups_dir()).is_some());
        self.claim(key, !is_group_link)
    }

    fn add_folder(&mut self, folder: &Path) {
        let mut files = Vec::new();
        files_under(folder, &mut files);
        for from in files {
            if let Some(to) = rebase(&path_text(&from), &self.src_root, self.dst.root()) {
                self.assets.push(Asset { from: AssetSource::File(from), to });
            }
        }
    }
}

/// `<root>` out of `<root>\Groups\<name>\<name>\<file>`, the layout of every group icon.
fn recorded_root(group: &Group) -> Option<PathBuf> {
    let icon = Path::new(&group.group_icon);
    let folder = icon.parent()?;
    let same_name = folder.file_name()?.eq_ignore_ascii_case(group.group_name.as_str());
    let groups = folder.parent()?.parent()?;
    let in_groups = groups.file_name()?.eq_ignore_ascii_case(embedded_app().paths.groups_dir.as_str());
    (same_name && in_groups).then(|| groups.parent().map(Path::to_path_buf)).flatten()
}

fn plan_group(group: &Group, roots: &[PathBuf], src: &DataPaths, dst: &DataPaths, existing: &GroupStore) -> PlannedGroup {
    let name = group.group_name.clone();
    let mut mapper = Mapper { roots: roots.to_vec(), src_root: src.root().to_path_buf(), dst, assets: Vec::new() };
    let mut group = group.clone();
    mapper.add_folder(&src.groups_dir().join(&name).join(&name));
    let icon = mapper.claim(&group.group_icon, true);
    let shortcut_icon = icon.as_ref().map(PathBuf::from);
    group.group_icon = icon.unwrap_or(group.group_icon);
    for (key, mut data) in std::mem::take(&mut group.path) {
        data.icon = data.icon.take().map(|i| mapper.claim(&i, true).unwrap_or(i));
        group.path.insert(mapper.item_key(&key).unwrap_or(key), data);
    }
    PlannedGroup {
        item_count: group.path.len(),
        icon_preview: preview(&mapper.assets, shortcut_icon.as_deref()),
        exists_already: existing.find_by_name(&name).is_some(),
        missing_paths: missing_paths(&group, &[dst.groups_dir(), dst.start_shortcuts_dir()]),
        name,
        assets: mapper.assets,
        group,
        clamp_columns: false,
        shortcut_icon,
    }
}

/// The original image next to the group icon (`<stem>.png`) or the icon itself.
fn preview(assets: &[Asset], icon: Option<&Path>) -> Option<AssetSource> {
    let icon = icon?;
    let png = icon.with_extension("png");
    let pick = |wanted: &Path| assets.iter().find(|a| a.to == wanted).map(|a| a.from.clone());
    pick(&png).or_else(|| pick(icon))
}

/// Lists the groups of an AppGroup data dir (`appgroups.json`) without writing anything.
pub fn preview_appgroup(source_root: &Path, dst: &DataPaths) -> Result<ImportPlan, AppError> {
    let src = source_paths(source_root);
    let imported = GroupStore::load(&src.groups_file())?;
    let existing = GroupStore::load(&dst.groups_file())?;
    let mut roots: Vec<PathBuf> = imported.groups.values().filter_map(recorded_root).collect();
    roots.extend(default_appgroup_dir());
    roots.push(source_root.to_path_buf());
    let mut plan = ImportPlan::default();
    for group in imported.groups.values() {
        if is_valid_group_name(&group.group_name) {
            plan.groups.push(plan_group(group, &roots, &src, dst, &existing));
        } else {
            plan.rejected.push(group.group_name.clone());
        }
    }
    Ok(plan)
}
