//! TaskbarGroups import (`config\<group>\ObjectData.xml`), following AppGroup's `TbgImporter`.

use std::path::{Path, PathBuf};

use roxmltree::Node;

use super::plan::{Asset, AssetSource, ImportPlan, PlannedGroup};
use super::rewrite::{is_missing, is_valid_group_name, path_text};
use super::storage_err;
use crate::config::embedded_app;
use crate::icons::cache::hash_hex;
use crate::model::{Group, GroupStore, PathData};
use crate::paths::DataPaths;
use crate::AppError;

const XML_FILE: &str = "ObjectData.xml";
const GROUP_IMAGE: &str = "GroupImage.png";
const GROUP_ICON: &str = "GroupIcon.ico";
const ITEM_ICON_DIR: &str = "Icons";
const CONFIG_DIR: &str = "config";
const NAME_TAGS: [&str; 2] = ["n", "name"];
const SHORTCUT_LIST: &str = "ShortcutList";
const SHORTCUT: &str = "ProgramShortcut";
const TBG_ICON_TAG: &str = "_tbg_";
const REGULAR_STEM: &str = "_regular";

fn child_text(node: Node, tags: &[&str]) -> String {
    node.children()
        .filter(Node::is_element)
        .find(|c| tags.iter().any(|t| c.tag_name().name().eq_ignore_ascii_case(t)))
        .and_then(|c| c.text())
        .map(|t| t.trim().to_string())
        .unwrap_or_default()
}

/// `root\config`, or `root\<single sub folder>\config`.
pub fn resolve_config_dir(root: &Path) -> Result<PathBuf, AppError> {
    let direct = root.join(CONFIG_DIR);
    if direct.is_dir() {
        return Ok(direct);
    }
    let nested = std::fs::read_dir(root).map_err(|e| storage_err(&format!("read {}", root.display()), e))?;
    nested
        .flatten()
        .map(|e| e.path().join(CONFIG_DIR))
        .find(|p| p.is_dir())
        .ok_or_else(|| AppError::Storage(format!("no '{CONFIG_DIR}' folder inside {}", root.display())))
}

struct Item {
    file_path: String,
    name: String,
    args: String,
}

fn parse_items(root: Node) -> Vec<Item> {
    let Some(list) = root.children().find(|c| c.has_tag_name(SHORTCUT_LIST)) else { return Vec::new() };
    list.children()
        .filter(|c| c.has_tag_name(SHORTCUT))
        .map(|sc| Item {
            file_path: child_text(sc, &["FilePath"]),
            name: child_text(sc, &NAME_TAGS),
            args: child_text(sc, &["Arguments"]),
        })
        .filter(|i| !i.file_path.is_empty())
        .collect()
}

fn item_icon_name(file_path: &str) -> String {
    let file = file_path.rsplit(['\\', '/']).next().unwrap_or(file_path);
    format!("{file}{TBG_ICON_TAG}{}.png", hash_hex(file_path))
}

fn plan_group(dir: &Path, doc: &roxmltree::Document, paths: &DataPaths, existing: &GroupStore) -> Option<PlannedGroup> {
    let root = doc.root_element();
    let folder = dir.file_name()?.to_string_lossy().into_owned();
    let name = Some(child_text(root, &NAME_TAGS)).filter(|n| !n.is_empty()).unwrap_or(folder);
    if !is_valid_group_name(&name) {
        return None;
    }
    let items = parse_items(root);
    let defaults = &embedded_app().group_defaults;
    let columns = child_text(root, &["Width"]).parse::<i64>().unwrap_or(defaults.group_col);
    let mut group = Group { group_name: name.clone(), group_col: Some(columns), ..Group::default() };
    let mut assets = Vec::new();
    for item in &items {
        let icon_src = dir.join(ITEM_ICON_DIR).join(format!("{}.png", item.name));
        let icon = (!item.name.is_empty() && icon_src.is_file()).then(|| paths.icons_dir().join(item_icon_name(&item.file_path)));
        if let Some(to) = &icon {
            assets.push(Asset { from: AssetSource::File(icon_src), to: to.clone() });
        }
        group.path.insert(item.file_path.clone(), PathData {
            tooltip: Some(item.name.clone()).filter(|n| !n.is_empty()),
            args: Some(item.args.clone()).filter(|a| !a.is_empty()),
            icon: icon.map(|p| path_text(&p)),
            ..PathData::default()
        });
    }
    apply_defaults(&mut group);
    let (shortcut_icon, icon_preview) = group_assets(dir, &name, paths, &mut group, &mut assets);
    Some(PlannedGroup {
        item_count: group.path.len(),
        missing_paths: group.path.keys().filter(|k| is_missing(k)).cloned().collect(),
        exists_already: existing.find_by_name(&name).is_some(),
        name, group, assets, icon_preview, shortcut_icon,
        clamp_columns: true,
    })
}

fn apply_defaults(group: &mut Group) {
    let d = &embedded_app().group_defaults;
    group.show_labels = Some(d.show_labels);
    group.label_size = Some(d.label_size);
    group.label_position = Some(d.label_position.clone());
    group.header_position = Some(d.header_position.clone());
    group.layout = Some(d.layout.clone());
    group.show_on_tray = Some(d.show_on_tray);
}

/// Copies `GroupIcon.ico` / `GroupImage.png` as `<name>_regular.*`; returns (shortcut icon, preview).
fn group_assets(dir: &Path, name: &str, paths: &DataPaths, group: &mut Group, assets: &mut Vec<Asset>) -> (Option<PathBuf>, Option<AssetSource>) {
    let target = paths.groups_dir().join(name).join(name);
    let mut icon = None;
    let mut preview = None;
    for (file, ext) in [(GROUP_ICON, "ico"), (GROUP_IMAGE, "png")] {
        let from = dir.join(file);
        if !from.is_file() {
            continue;
        }
        let to = target.join(format!("{name}{REGULAR_STEM}.{ext}"));
        assets.push(Asset { from: AssetSource::File(from.clone()), to: to.clone() });
        if ext == "ico" {
            group.group_icon = path_text(&to);
            icon = Some(to);
        } else {
            preview = Some(AssetSource::File(from));
        }
    }
    (icon, preview)
}

/// Lists TaskbarGroups groups in a `config` folder without writing anything.
pub fn preview_taskbargroups(config_dir: &Path, paths: &DataPaths) -> Result<ImportPlan, AppError> {
    let existing = GroupStore::load(&paths.groups_file())?;
    let mut plan = ImportPlan::default();
    let mut dirs: Vec<_> = std::fs::read_dir(config_dir)
        .map_err(|e| storage_err(&format!("read {}", config_dir.display()), e))?
        .flatten()
        .map(|e| e.path())
        .collect();
    dirs.sort();
    for dir in dirs.iter().filter(|d| d.join(XML_FILE).is_file()) {
        let text = std::fs::read_to_string(dir.join(XML_FILE)).map_err(|e| storage_err("read ObjectData.xml", e))?;
        let doc = roxmltree::Document::parse(text.trim_start_matches('\u{feff}')).map_err(|e| storage_err("parse ObjectData.xml", e))?;
        match plan_group(dir, &doc, paths, &existing) {
            Some(group) => plan.groups.push(group),
            None => plan.rejected.push(dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()),
        }
    }
    Ok(plan)
}
