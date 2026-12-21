//! Saving a group from the editor (`EditGroupWindow.CreateShortcut_Click`): icon files, group
//! shortcut, pinned shortcut, jump list, `appgroups.json`, old folder cleanup on rename.

use std::path::PathBuf;

use super::dirs::{self, group_dir, hidden_dir, same_name};
use super::icon_files::{write_group_icon, IconChoice};
use super::taskbar::{sync_group, update_pinned};
use super::validate::{validate, validate_name_and_icon, Invalid};
use super::OpsContext;
use crate::icons::{GridItem, IconService};
use crate::model::{Group, GroupStore};
use crate::shell::lnk_write::write_group_shortcut;
use crate::shell::pinned::{refresh_item, refresh_shell_icons};
use crate::AppError;

/// What the editor hands over. `id` and `original_name` are `None` for a new group.
#[derive(Debug, Clone, Default)]
pub struct GroupDraft {
    pub id: Option<String>,
    pub original_name: Option<String>,
    pub group: Group,
    pub icon: IconChoice,
}

#[derive(Debug)]
pub enum SaveError {
    Invalid(Invalid),
    Failed(AppError),
}

impl From<AppError> for SaveError {
    fn from(e: AppError) -> Self {
        Self::Failed(e)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveOutcome {
    pub id: String,
    pub renamed: bool,
    pub ico: PathBuf,
    pub lnk: PathBuf,
}

/// Ids are renumbered on reorder, so the edited group is looked up by id and confirmed by name.
pub fn resolve_id(store: &GroupStore, id: Option<&str>, original_name: Option<&str>) -> Option<String> {
    let by_id = id.filter(|i| match (store.groups.get(*i), original_name) {
        (Some(g), Some(name)) => same_name(&g.group_name, name),
        (Some(_), None) => true,
        (None, _) => false,
    });
    by_id.map(str::to_string).or_else(|| original_name.and_then(|n| store.find_by_name(n).map(|(k, _)| k.clone())))
}

/// Items in the order a grid icon uses: file name order when sorted alphabetically.
pub fn grid_items(group: &Group) -> Vec<GridItem> {
    let mut items: Vec<GridItem> = group
        .path
        .iter()
        .map(|(path, data)| GridItem::new(path, data.icon.as_deref()))
        .collect();
    if crate::popup::items::is_alphabetical(group) {
        items.sort_by_key(|item| item.path.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default());
    }
    items
}

pub fn save_group(ctx: &OpsContext, icons: &IconService, draft: &GroupDraft) -> Result<SaveOutcome, SaveError> {
    let mut store = GroupStore::load(&ctx.paths.groups_file())?;
    let existing = resolve_id(&store, draft.id.as_deref(), draft.original_name.as_deref());
    let mut group = draft.group.clone();
    group.group_name = group.group_name.trim().to_string();
    validate(&group, &draft.icon, &store, existing.as_deref()).map_err(SaveError::Invalid)?;
    let name = group.group_name.clone();
    let groups_dir = ctx.paths.groups_dir();
    let hidden = hidden_dir(&groups_dir, &name);
    dirs::create(&hidden)?;
    dirs::set_hidden(&hidden);
    let ico = write_group_icon(icons, &draft.icon, &name, &hidden, &grid_items(&group))?;
    group.group_icon = ico.to_string_lossy().into_owned();
    let lnk = write_group_shortcut(&groups_dir, &name, &ctx.exe, &ico)?;
    refresh_item(&lnk);
    let id = existing.unwrap_or_else(|| store.next_id());
    store.groups.insert(id.clone(), group);
    store.save(&ctx.paths.groups_file(), ctx.paths.temp_suffix())?;
    let old = draft.original_name.as_deref().filter(|o| *o != name);
    sync_group(ctx, &id, old.or(Some(&name)), &name, &ico);
    if let Some(old) = old.filter(|o| !same_name(o, &name)) {
        dirs::remove(&group_dir(&groups_dir, old))?;
    }
    dirs::remove_other_subdirs(&group_dir(&groups_dir, &name), &hidden);
    Ok(SaveOutcome { id, renamed: old.is_some(), ico, lnk })
}

/// Rebuilds a grid group icon in place without rewriting `appgroups.json`.
pub fn regenerate_group_icon(ctx: &OpsContext, icons: &IconService, draft: &GroupDraft) -> Result<PathBuf, SaveError> {
    if !matches!(draft.icon, IconChoice::Grid(_)) {
        return Err(SaveError::Invalid(Invalid::IconRequired));
    }
    let store = GroupStore::load(&ctx.paths.groups_file())?;
    let existing = resolve_id(&store, draft.id.as_deref(), draft.original_name.as_deref());
    let mut group = draft.group.clone();
    group.group_name = group.group_name.trim().to_string();
    validate_name_and_icon(&group, &draft.icon, &store, existing.as_deref()).map_err(SaveError::Invalid)?;
    let name = group.group_name.clone();
    let hidden = hidden_dir(&ctx.paths.groups_dir(), &name);
    dirs::create(&hidden)?;
    dirs::set_hidden(&hidden);
    let ico = write_group_icon(icons, &draft.icon, &name, &hidden, &grid_items(&group))?;
    refresh_item(&ico);
    if draft.original_name.as_deref() == Some(name.as_str()) {
        if let Some(lnk) = ctx.pinned_dir.as_deref().and_then(|dir| update_pinned(dir, &name, &name, &ctx.exe, &ico)) {
            refresh_item(&lnk);
        }
    }
    refresh_shell_icons();
    Ok(ico)
}
