//! Opens dropped files with an item. The item is resolved again here, so the rule against shells
//! holds whatever the picture showed.

use std::path::{Path, PathBuf};

use windows::core::{w, PCWSTR};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_LOCAL_SERVER};
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::{
    ApplicationActivationManager, IApplicationActivationManager, ILFree, SHCreateShellItemArrayFromIDLists, SHParseDisplayName,
};

use super::facts;
use super::quote::parameters;
use super::support::AppKind;
use crate::config::{DropConfig, LaunchConfig};
use crate::launch::{open as launch_open, open_in, working_dir_for};
use crate::shell::com::ComGuard;
use crate::shell::lnk::read_lnk;

fn activate_for_files(aumid: &str, files: &[PathBuf]) -> windows::core::Result<()> {
    let id: Vec<u16> = aumid.encode_utf16().chain(std::iter::once(0)).collect();
    let mut list: Vec<*const ITEMIDLIST> = Vec::new();
    // SAFETY: NUL-terminated names; every PIDL is freed after the array copied them.
    unsafe {
        let result = (|| {
            for file in files {
                let name: Vec<u16> = file.as_os_str().to_string_lossy().encode_utf16().chain(std::iter::once(0)).collect();
                let mut pidl: *mut ITEMIDLIST = std::ptr::null_mut();
                SHParseDisplayName(PCWSTR(name.as_ptr()), None, &mut pidl, 0, None)?;
                list.push(pidl);
            }
            let array = SHCreateShellItemArrayFromIDLists(&list)?;
            let manager: IApplicationActivationManager = CoCreateInstance(&ApplicationActivationManager, None, CLSCTX_LOCAL_SERVER)?;
            manager.ActivateForFile(PCWSTR(id.as_ptr()), &array, w!("open")).map(|_| ())
        })();
        list.iter().for_each(|p| ILFree(Some(*p)));
        result
    }
}

/// `Err` carries the reason for the log.
pub fn open_files(path: &str, args: &str, files: &[PathBuf], drop: &DropConfig, launch: &LaunchConfig) -> Result<(), String> {
    let _com = ComGuard::new();
    match facts::kind(path, args, &drop.refused_exes, |p: &Path| read_lnk(p).ok()) {
        AppKind::Program { exe, args, dir } => {
            let explorer = Path::new(&exe).file_name().is_some_and(|n| n.eq_ignore_ascii_case(facts::EXPLORER));
            if explorer && !files.iter().all(|f| f.is_dir()) {
                return Err("Explorer takes folders only".into());
            }
            let all = parameters(&args, files, drop.max_parameter_units).ok_or("too many or unusable file names")?;
            match dir.or_else(|| working_dir_for(&exe)) {
                Some(dir) => open_in(launch, &exe, &all, &dir).map_err(|e| e.to_string()),
                None => launch_open(launch, &exe, &all).map_err(|e| e.to_string()),
            }
        }
        AppKind::Packaged { aumid } => activate_for_files(&aumid, files).map_err(|e| e.to_string()),
        AppKind::Refused => Err("this item does not take files".into()),
    }
}
