//! Taskbar jump list for a group's pinned shortcut (`ICustomDestinationList`).
//!
//! The list is keyed by an explicit AppUserModelID that `lnk_write::group_lnk_spec` also stores in the
//! group shortcut, so any process can (re)build it without being the process the shortcut launched.

use std::path::Path;

use windows::core::{Interface, PCWSTR};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::UI::Shell::Common::{IObjectArray, IObjectCollection};
use windows::Win32::UI::Shell::{
    DestinationList, EnumerableObjectCollection, ICustomDestinationList,
};

use super::com::ComGuard;
use super::lnk_write::{build_link, group_app_id, wide, LnkSpec};
use crate::config::embedded_app;
use crate::AppError;

/// Inputs for one group's jump list; titles come from the active locale.
pub struct JumpListSpec<'a> {
    pub group_id: &'a str,
    pub group_name: &'a str,
    pub exe: &'a Path,
    pub edit_title: &'a str,
    pub launch_all_title: &'a str,
}

fn com_err(what: &str, e: windows::core::Error) -> AppError {
    AppError::Storage(format!("jump list {what}: {e}"))
}

/// `EditGroupWindow --id=N` and `LaunchAll --groupName="X"` command lines.
pub fn task_arguments(spec: &JumpListSpec) -> (String, String) {
    let cli = &embedded_app().cli;
    let edit = format!("{} {}{}", cli.edit_command, cli.id_option, spec.group_id);
    let launch_all = format!("{} {}\"{}\"", cli.launch_all_command, cli.group_name_option, spec.group_name);
    (edit, launch_all)
}

fn task_link(spec: &JumpListSpec, args: String, title: &str) -> windows::core::Result<windows::Win32::UI::Shell::IShellLinkW> {
    build_link(&LnkSpec {
        target: spec.exe.to_string_lossy().into_owned(),
        args,
        working_dir: spec.exe.parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default(),
        title: Some(title.to_string()),
        ..LnkSpec::default()
    })
}

fn tasks(spec: &JumpListSpec) -> windows::core::Result<IObjectArray> {
    let (edit, launch_all) = task_arguments(spec);
    // SAFETY: in-process COM objects used on this thread.
    unsafe {
        let collection: IObjectCollection = CoCreateInstance(&EnumerableObjectCollection, None, CLSCTX_INPROC_SERVER)?;
        collection.AddObject(&task_link(spec, edit, spec.edit_title)?)?;
        collection.AddObject(&task_link(spec, launch_all, spec.launch_all_title)?)?;
        collection.cast()
    }
}

/// Replaces the user-task list for the group's AppUserModelID.
pub fn set_group_jumplist(spec: &JumpListSpec) -> Result<(), AppError> {
    let _com = ComGuard::new();
    let app_id = wide(&group_app_id(spec.group_name));
    let run = || -> windows::core::Result<()> {
        // SAFETY: `app_id` outlives the calls; the list object is used on this thread only.
        unsafe {
            let list: ICustomDestinationList = CoCreateInstance(&DestinationList, None, CLSCTX_INPROC_SERVER)?;
            list.SetAppID(PCWSTR(app_id.as_ptr()))?;
            let mut min_slots = 0u32;
            let _removed: IObjectArray = list.BeginList(&mut min_slots)?;
            list.AddUserTasks(&tasks(spec)?)?;
            list.CommitList()
        }
    };
    run().map_err(|e| com_err("set", e))
}

/// Removes the group's jump list (rename/delete cleanup).
pub fn delete_group_jumplist(group_name: &str) -> Result<(), AppError> {
    let _com = ComGuard::new();
    let app_id = wide(&group_app_id(group_name));
    // SAFETY: `app_id` outlives the call.
    let result = unsafe {
        CoCreateInstance::<_, ICustomDestinationList>(&DestinationList, None, CLSCTX_INPROC_SERVER)
            .and_then(|list| list.DeleteList(PCWSTR(app_id.as_ptr())))
    };
    result.map_err(|e| com_err("delete", e))
}

#[cfg(test)]
#[path = "jumplist_tests.rs"]
mod jumplist_tests;
