//! Taskbar integration of a group: pinned shortcut, jump list and the "Force Taskbar Update" sweep.
//! Explorer is never restarted; the shell is asked to re-read icons instead.

use std::path::{Path, PathBuf};

use super::OpsContext;
use crate::model::GroupStore;
use crate::shell::com::ComGuard;
use crate::shell::jumplist::{delete_group_jumplist, set_group_jumplist, JumpListSpec};
use crate::shell::lnk_write::{group_lnk_spec, write_group_shortcut, write_lnk};
use crate::shell::pinned::{find_pinned, refresh_item, refresh_shell_icons};

/// Rewrites the pinned shortcut of `old_name` for `new_name` (arguments, description, icon, app id).
/// The file keeps its name so the taskbar pin stays attached. Returns the shortcut when one was found.
pub fn update_pinned(dir: &Path, old_name: &str, new_name: &str, exe: &Path, icon: &Path) -> Option<PathBuf> {
    let _com = ComGuard::new();
    let lnk = find_pinned(dir, old_name)?;
    write_lnk(&lnk, &group_lnk_spec(new_name, exe, icon)).ok()?;
    Some(lnk)
}

/// Pinned shortcut + jump list for one saved group; failures are not fatal for a save.
pub fn sync_group(ctx: &OpsContext, id: &str, old_name: Option<&str>, name: &str, icon: &Path) {
    refresh_item(icon);
    if let Some(dir) = &ctx.pinned_dir {
        if let Some(lnk) = update_pinned(dir, old_name.unwrap_or(name), name, &ctx.exe, icon) {
            refresh_item(&lnk);
            refresh_shell_icons();
        }
    }
    let Some(titles) = &ctx.jump_titles else { return };
    if let Some(old) = old_name.filter(|o| *o != name) {
        let _ = delete_group_jumplist(old);
    }
    let spec = JumpListSpec { group_id: id, group_name: name, exe: &ctx.exe, edit_title: &titles.edit, launch_all_title: &titles.launch_all };
    let _ = set_group_jumplist(&spec);
}

/// Jump lists carry the group id, so every list is rebuilt after ids were renumbered.
pub fn refresh_jumplists(ctx: &OpsContext, store: &GroupStore) {
    let Some(titles) = &ctx.jump_titles else { return };
    for (id, group) in &store.groups {
        let spec = JumpListSpec { group_id: id, group_name: &group.group_name, exe: &ctx.exe, edit_title: &titles.edit, launch_all_title: &titles.launch_all };
        let _ = set_group_jumplist(&spec);
    }
}

/// Re-syncs every group: group shortcut, pinned shortcut icon, jump list; then refreshes shell icons.
/// Returns how many group shortcuts were written.
pub fn force_update(ctx: &OpsContext, store: &GroupStore) -> usize {
    let groups_dir = ctx.paths.groups_dir();
    let mut written = 0;
    for (id, group) in &store.groups {
        let name = group.group_name.as_str();
        let icon = PathBuf::from(&group.group_icon);
        let icon = if icon.is_file() { icon } else { PathBuf::new() };
        if write_group_shortcut(&groups_dir, name, &ctx.exe, &icon).is_ok() {
            written += 1;
        }
        sync_group(ctx, id, None, name, &icon);
    }
    refresh_shell_icons();
    written
}
