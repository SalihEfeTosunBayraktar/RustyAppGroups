//! Drag-reorder inside the popup: index moves, new `path` order, grid icon refresh.

use std::path::Path;

use indexmap::IndexMap;

use super::grayscale::remove_stale_bw;
use crate::icons::{GridItem, IconService};
use crate::model::{Group, GroupStore, PathData};
use crate::paths::DataPaths;
use crate::AppError;

const GRID_MARKER: &str = "grid";
const GRID3_MARKER: &str = "grid3";

/// Moves the element at `from` to `to`, shifting the ones between.
pub fn move_item<T>(items: &mut Vec<T>, from: usize, to: usize) {
    if from >= items.len() || to >= items.len() || from == to {
        return;
    }
    let item = items.remove(from);
    items.insert(to, item);
}

/// `group.path` rebuilt in `order` (paths); unknown paths are skipped, missing ones keep their place at the end.
pub fn reordered(group: &Group, order: &[String]) -> IndexMap<String, PathData> {
    let mut out: IndexMap<String, PathData> = order
        .iter()
        .filter_map(|p| group.path.get(p).map(|d| (p.clone(), d.clone())))
        .collect();
    for (p, d) in &group.path {
        out.entry(p.clone()).or_insert_with(|| d.clone());
    }
    out
}

/// Grid edge of a generated grid group icon (`..._grid3.ico` = 3, `..._grid.ico` = 2), else `None`.
pub fn grid_of(group_icon: &str) -> Option<u32> {
    let name = Path::new(group_icon).file_name()?.to_string_lossy().to_lowercase();
    if name.contains(GRID3_MARKER) {
        Some(3)
    } else {
        name.contains(GRID_MARKER).then_some(2)
    }
}

/// Writes the new order of `group_name` to appgroups.json and regenerates its grid icon if it has one.
pub fn save_order(
    paths: &DataPaths,
    group_name: &str,
    order: &[String],
    icons: Option<&IconService>,
    bw_suffix: &str,
) -> Result<(), AppError> {
    let mut store = GroupStore::load(&paths.groups_file())?;
    let Some(id) = store.find_by_name(group_name).map(|(id, _)| id.clone()) else {
        return Ok(());
    };
    let group = store.groups.get_mut(&id).ok_or_else(|| AppError::Storage(group_name.to_string()))?;
    group.path = reordered(group, order);
    let icon = group.group_icon.clone();
    let items: Vec<GridItem> = group
        .path
        .iter()
        .map(|(path, data)| GridItem::new(path, data.icon.as_deref()))
        .collect();
    store.save(&paths.groups_file(), paths.temp_suffix())?;
    if let (Some(grid), Some(service)) = (grid_of(&icon), icons) {
        let icon_path = Path::new(&icon);
        let image = service.render_grid(&items, grid).map_err(|e| AppError::Storage(e.to_string()))?;
        service.write_ico(&image, icon_path).map_err(|e| AppError::Storage(e.to_string()))?;
        remove_stale_bw(icon_path, bw_suffix);
    }
    Ok(())
}
