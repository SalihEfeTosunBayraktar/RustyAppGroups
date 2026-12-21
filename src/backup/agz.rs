use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

use zip::ZipArchive;

use crate::config::embedded_app;
use crate::import::rewrite::{is_valid_group_name, missing_paths, path_text, rebase_group_link, rewrite_keys};
use crate::import::{storage_err, Asset, AssetSource, ImportPlan, PlannedGroup};
use crate::model::{Group, GroupStore};
use crate::paths::DataPaths;
use crate::AppError;

const ENTRY_SEPARATOR: char = '/';
const LNK_EXT: &str = ".lnk";
const PNG_EXT: &str = "png";

/// Entry name -> safe relative path, or `None` for traversal, absolute or odd entries.
fn safe_relative(entry: &str) -> Option<PathBuf> {
    let mut rel = PathBuf::new();
    for part in entry.split(ENTRY_SEPARATOR).filter(|p| !p.is_empty()) {
        if part == ".." || part == "." || part.contains(['\\', ':']) {
            return None;
        }
        rel.push(part);
    }
    Some(rel)
}

struct Backup {
    file: PathBuf,
    entries: Vec<String>,
}

impl Backup {
    fn assets_for(&self, name: &str, root: &Path) -> Vec<Asset> {
        let groups = &embedded_app().paths.groups_dir;
        let prefix = format!("{groups}{ENTRY_SEPARATOR}{name}{ENTRY_SEPARATOR}").to_lowercase();
        self.entries
            .iter()
            .filter(|e| e.to_lowercase().starts_with(&prefix))
            .filter(|e| !e.ends_with(ENTRY_SEPARATOR) && !e.to_lowercase().ends_with(LNK_EXT))
            .filter_map(|e| {
                let to = root.join(safe_relative(e)?);
                Some(Asset { from: AssetSource::Zip { archive: self.file.clone(), entry: e.clone() }, to })
            })
            .collect()
    }
}

fn read_json(file: &Path) -> Result<(Backup, GroupStore), AppError> {
    let handle = File::open(file).map_err(|e| storage_err(&format!("open {}", file.display()), e))?;
    let mut archive = ZipArchive::new(handle).map_err(|e| storage_err("not a valid .agz", e))?;
    // An entry with an undecodable name is skipped instead of failing the whole backup
    let entries: Vec<String> = archive.file_names().filter_map(Result::ok).map(|n| n.into_owned()).collect();
    let wanted = embedded_app().paths.groups_file.to_lowercase();
    let json = entries
        .iter()
        .find(|e| e.to_lowercase() == wanted)
        .ok_or_else(|| AppError::Storage(format!("{wanted} not found in backup")))?;
    let mut text = String::new();
    archive
        .by_name(json)
        .and_then(|mut f| f.read_to_string(&mut text).map_err(Into::into))
        .map_err(|e| storage_err(&format!("read {json}"), e))?;
    let store = GroupStore::from_json_str(text.trim_start_matches('\u{feff}'))?;
    Ok((Backup { file: file.to_path_buf(), entries }, store))
}

fn file_name_of(path: &str) -> &str {
    path.rsplit(['\\', ENTRY_SEPARATOR]).next().unwrap_or_default()
}

fn plan_group(backup: &Backup, group: &Group, existing: &GroupStore, paths: &DataPaths) -> PlannedGroup {
    let name = group.group_name.clone();
    let assets = backup.assets_for(&name, paths.root());
    let mut group = group.clone();
    let icon_file = file_name_of(&group.group_icon).to_lowercase();
    let icon_asset = assets.iter().find(|a| {
        !icon_file.is_empty() && a.to.file_name().is_some_and(|n| n.to_string_lossy().to_lowercase() == icon_file)
    });
    let shortcut_icon = icon_asset.map(|a| a.to.clone());
    if let Some(icon) = &shortcut_icon {
        group.group_icon = path_text(icon);
    }
    let groups_dir = paths.groups_dir();
    rewrite_keys(&mut group, |key| rebase_group_link(key, &groups_dir).map(|p| path_text(&p)));
    let missing_paths = missing_paths(&group, &[groups_dir, paths.start_shortcuts_dir()]);
    PlannedGroup {
        item_count: group.path.len(),
        icon_preview: preview_icon(&assets, shortcut_icon.as_deref()),
        exists_already: existing.find_by_name(&name).is_some(),
        missing_paths,
        name,
        group,
        assets,
        clamp_columns: false,
        shortcut_icon,
    }
}

/// Prefer the original `.png` next to the group ico, else the ico itself.
fn preview_icon(assets: &[Asset], icon: Option<&Path>) -> Option<AssetSource> {
    let icon = icon?;
    let stem = icon.file_stem()?.to_string_lossy().to_lowercase();
    let same_stem = |a: &&Asset| a.to.parent() == icon.parent() && a.to.file_stem().is_some_and(|s| s.to_string_lossy().to_lowercase() == stem);
    let png = assets.iter().filter(same_stem).find(|a| a.to.extension().is_some_and(|e| e.eq_ignore_ascii_case(PNG_EXT)));
    png.or_else(|| assets.iter().find(|a| a.to == icon)).map(|a| a.from.clone())
}

/// Lists the groups in a `.agz` without writing anything.
pub fn preview_agz(file: &Path, paths: &DataPaths) -> Result<ImportPlan, AppError> {
    let (backup, imported) = read_json(file)?;
    let existing = GroupStore::load(&paths.groups_file())?;
    let mut plan = ImportPlan::default();
    for group in imported.groups.values() {
        if is_valid_group_name(&group.group_name) {
            plan.groups.push(plan_group(&backup, group, &existing, paths));
        } else {
            plan.rejected.push(group.group_name.clone());
        }
    }
    Ok(plan)
}

