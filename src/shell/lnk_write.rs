//! Creates and updates `.lnk` files through `IShellLinkW` + `IPersistFile`.

use std::path::{Path, PathBuf};

use windows::core::{Interface, PCWSTR, PROPVARIANT};
use windows::Win32::Foundation::BOOL;
use windows::Win32::Storage::EnhancedStorage::{PKEY_AppUserModel_ID, PKEY_Title};
use windows::Win32::System::Com::{CoCreateInstance, IPersistFile, CLSCTX_INPROC_SERVER};
use windows::Win32::UI::Shell::PropertiesSystem::{IPropertyStore, PROPERTYKEY};
use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};

use super::com::ComGuard;
use crate::config::embedded_app;
use crate::AppError;

/// Everything a shortcut can carry; empty strings are left unset.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LnkSpec {
    pub target: String,
    pub args: String,
    pub description: String,
    pub icon_path: String,
    pub icon_index: i32,
    pub working_dir: String,
    /// Explicit `System.AppUserModel.ID`, used to key the taskbar jump list.
    pub app_id: Option<String>,
    /// `System.Title`, used for jump list task entries.
    pub title: Option<String>,
}

pub(super) fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

fn set_text_property(link: &IShellLinkW, key: &PROPERTYKEY, value: &str) -> windows::core::Result<()> {
    let store: IPropertyStore = link.cast()?;
    // SAFETY: `key` and the PROPVARIANT outlive the call; the store is a live COM object.
    unsafe {
        store.SetValue(key, &PROPVARIANT::from(value))?;
        store.Commit()
    }
}

/// Fills a new shell link object from `spec` without saving it.
pub(super) fn build_link(spec: &LnkSpec) -> windows::core::Result<IShellLinkW> {
    // SAFETY: in-process shell link on this thread; every wide buffer lives until its call returns.
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        link.SetPath(PCWSTR(wide(&spec.target).as_ptr()))?;
        link.SetArguments(PCWSTR(wide(&spec.args).as_ptr()))?;
        link.SetDescription(PCWSTR(wide(&spec.description).as_ptr()))?;
        link.SetWorkingDirectory(PCWSTR(wide(&spec.working_dir).as_ptr()))?;
        if !spec.icon_path.is_empty() {
            link.SetIconLocation(PCWSTR(wide(&spec.icon_path).as_ptr()), spec.icon_index)?;
        }
        if let Some(id) = &spec.app_id {
            set_text_property(&link, &PKEY_AppUserModel_ID, id)?;
        }
        if let Some(title) = &spec.title {
            set_text_property(&link, &PKEY_Title, title)?;
        }
        Ok(link)
    }
}

/// Writes (or overwrites) the shortcut at `path`; the parent folder must exist.
pub fn write_lnk(path: &Path, spec: &LnkSpec) -> windows::core::Result<()> {
    let _com = ComGuard::new();
    let link = build_link(spec)?;
    let file: IPersistFile = link.cast()?;
    // SAFETY: the path buffer outlives the call.
    unsafe { file.Save(PCWSTR(wide(&path.to_string_lossy()).as_ptr()), BOOL::from(true)) }
}

/// Stable per-group AppUserModelID derived from the group name.
pub fn group_app_id(name: &str) -> String {
    let hash = crate::icons::cache::hash_hex(&name.to_lowercase());
    embedded_app().app.group_app_id.replace("{hash}", &hash)
}

/// The group shortcut as AppGroup writes it: exe + `"<Name>"`, icon = group ico, workdir = exe dir.
pub fn group_lnk_spec(name: &str, exe: &Path, icon: &Path) -> LnkSpec {
    let app = &embedded_app().app;
    LnkSpec {
        target: exe.to_string_lossy().into_owned(),
        args: format!("\"{name}\""),
        description: app.group_shortcut_description.replace("{name}", name),
        icon_path: icon.to_string_lossy().into_owned(),
        icon_index: 0,
        working_dir: exe.parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default(),
        app_id: Some(group_app_id(name)),
        title: None,
    }
}

/// Writes `<groups_dir>\<name>\<name>.lnk` and returns its path.
pub fn write_group_shortcut(groups_dir: &Path, name: &str, exe: &Path, icon: &Path) -> Result<PathBuf, AppError> {
    let folder = groups_dir.join(name);
    std::fs::create_dir_all(&folder)
        .map_err(|e| AppError::Storage(format!("create {}: {e}", folder.display())))?;
    let lnk = folder.join(format!("{name}.lnk"));
    write_lnk(&lnk, &group_lnk_spec(name, exe, icon))
        .map_err(|e| AppError::Storage(format!("write {}: {e}", lnk.display())))?;
    Ok(lnk)
}

#[cfg(test)]
#[path = "lnk_write_tests.rs"]
mod lnk_write_tests;
