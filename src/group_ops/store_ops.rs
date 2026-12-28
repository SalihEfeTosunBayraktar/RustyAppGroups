//! Main window row actions: delete, duplicate, reorder (ids renumbered 1..N, as AppGroup does).

use std::path::PathBuf;

use super::dirs::{self, group_dir, hidden_dir};
use super::taskbar::{refresh_jumplists, sync_group};
use super::OpsContext;
use crate::model::GroupStore;
use crate::shell::jumplist::delete_group_jumplist;
use crate::shell::lnk_write::write_group_shortcut;
use crate::AppError;

fn load(ctx: &OpsContext) -> Result<GroupStore, AppError> {
    GroupStore::load(&ctx.paths.groups_file())
}

fn save(ctx: &OpsContext, store: &GroupStore) -> Result<(), AppError> {
    store.save(&ctx.paths.groups_file(), ctx.paths.temp_suffix())
}

fn missing(id: &str) -> AppError {
    AppError::Storage(format!("group {id} not found"))
}

/// Removes the group from `appgroups.json`, its folder and its jump list. Returns its name.
pub fn delete_group(ctx: &OpsContext, id: &str) -> Result<String, AppError> {
    let mut store = load(ctx)?;
    let group = store.groups.shift_remove(id).ok_or_else(|| missing(id))?;
    save(ctx, &store)?;
    dirs::remove(&group_dir(&ctx.paths.groups_dir(), &group.group_name))?;
    if ctx.jump_titles.is_some() {
        let _ = delete_group_jumplist(&group.group_name);
    }
    Ok(group.group_name)
}

/// `<name><suffix>`, then `<name><suffix> 2`, 3, ... until no group uses it.
pub fn unique_copy_name(store: &GroupStore, name: &str, suffix: &str) -> String {
    let base = format!("{name}{suffix}");
    (1..)
        .map(|n| if n == 1 { base.clone() } else { format!("{base} {n}") })
        .find(|candidate| store.is_name_unique(candidate, None))
        .unwrap_or(base)
}

/// Copies a group under a unique name (folder, icons, a fresh shortcut). Returns the new id.
pub fn duplicate_group(ctx: &OpsContext, id: &str) -> Result<String, AppError> {
    let mut store = load(ctx)?;
    let mut group = store.groups.get(id).cloned().ok_or_else(|| missing(id))?;
    let (old, new) = (group.group_name.clone(), unique_copy_name(&store, &group.group_name, &ctx.copy_suffix));
    let groups_dir = ctx.paths.groups_dir();
    let source = group_dir(&groups_dir, &old);
    if source.is_dir() {
        dirs::copy_renamed(&source, &group_dir(&groups_dir, &new), &old, &new)?;
        dirs::set_hidden(&hidden_dir(&groups_dir, &new));
    }
    let icon_name = PathBuf::from(&group.group_icon).file_name().map(|f| f.to_string_lossy().replace(&old, &new));
    let icon = icon_name.map(|f| hidden_dir(&groups_dir, &new).join(f)).filter(|p| p.is_file());
    group.group_icon = icon.as_ref().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
    group.group_name = new.clone();
    // A shortcut key belongs to one group
    group.set_shortcut(None);
    let new_id = store.add(group);
    save(ctx, &store)?;
    let icon = icon.unwrap_or_default();
    write_group_shortcut(&groups_dir, &new, &ctx.exe, &icon)?;
    sync_group(ctx, &new_id, None, &new, &icon);
    Ok(new_id)
}

/// Moves the group at position `from` to position `to` and renumbers ids.
pub fn move_in(store: &mut GroupStore, from: usize, to: usize) -> bool {
    let len = store.groups.len();
    if from >= len || to >= len || from == to {
        return false;
    }
    store.groups.move_index(from, to);
    store.renumber();
    true
}

pub fn reorder_groups(ctx: &OpsContext, from: usize, to: usize) -> Result<bool, AppError> {
    let mut store = load(ctx)?;
    if !move_in(&mut store, from, to) {
        return Ok(false);
    }
    save(ctx, &store)?;
    refresh_jumplists(ctx, &store);
    Ok(true)
}
