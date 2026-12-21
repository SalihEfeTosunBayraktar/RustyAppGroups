//! Pinned taskbar shortcuts of a group (`TaskbarManager.cs`): lookup and icon swap.

use std::path::{Path, PathBuf};

use windows::core::{Interface, PCWSTR};
use windows::Win32::System::Com::{CoCreateInstance, IPersistFile, CLSCTX_INPROC_SERVER, STGM_READWRITE};
use windows::Win32::UI::Shell::{IShellLinkW, SHChangeNotify, ShellLink, SHCNE_ASSOCCHANGED, SHCNE_UPDATEITEM, SHCNF_FLUSH, SHCNF_PATHW};

use super::lnk::read_lnk;

const APPDATA_VAR: &str = "APPDATA";
const LNK_EXTENSION: &str = "lnk";

/// `%APPDATA%\<pinned_dir>` (the User Pinned\TaskBar folder).
pub fn pinned_dir(pinned_dir: &str) -> Option<PathBuf> {
    std::env::var_os(APPDATA_VAR).map(|base| PathBuf::from(base).join(pinned_dir))
}

/// AppGroup's rule: the shortcut's arguments contain `"<group name>"` (quoted).
pub fn args_match(args: &str, group_name: &str) -> bool {
    args.contains(&format!("\"{group_name}\""))
}

/// `.lnk` files in `dir`, in directory order.
pub fn shortcuts_in(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    entries
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case(LNK_EXTENSION)))
        .collect()
}

/// The pinned shortcut of `group_name` in `dir`; COM must be initialised on this thread.
pub fn find_pinned(dir: &Path, group_name: &str) -> Option<PathBuf> {
    shortcuts_in(dir).into_iter().find(|lnk| read_lnk(lnk).is_ok_and(|info| args_match(&info.args, group_name)))
}

/// Points the shortcut's icon at `icon` (index 0) and saves it; COM must be initialised.
pub fn set_icon(lnk: &Path, icon: &Path) -> windows::core::Result<()> {
    let wide = |p: &Path| -> Vec<u16> { p.to_string_lossy().encode_utf16().chain(std::iter::once(0)).collect() };
    let (lnk_w, icon_w) = (wide(lnk), wide(icon));
    // SAFETY: In-process shell link used on this thread; strings are NUL-terminated and live.
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        let file = link.cast::<IPersistFile>()?;
        file.Load(PCWSTR(lnk_w.as_ptr()), STGM_READWRITE)?;
        link.SetIconLocation(PCWSTR(icon_w.as_ptr()), 0)?;
        file.Save(PCWSTR(lnk_w.as_ptr()), true)
    }
}

/// Points the shortcut at `icon` only when it does not already, then reports the single changed
/// file to `notify`. Returns whether the shortcut was rewritten; COM must be initialised.
pub fn point_icon(lnk: &Path, icon: &Path, notify: &mut dyn FnMut(&Path)) -> windows::core::Result<bool> {
    let current = read_lnk(lnk)?;
    let same = current.icon_index == 0 && Path::new(&current.icon_path).as_os_str().eq_ignore_ascii_case(icon.as_os_str());
    if same {
        return Ok(false);
    }
    set_icon(lnk, icon)?;
    notify(lnk);
    Ok(true)
}

/// Whether `icon_path` names a grayscale variant (`<stem><suffix>`, e.g. `Dev_grid_bw.ico`).
pub fn is_bw_icon(icon_path: &str, suffix: &str) -> bool {
    let name = Path::new(icon_path).file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
    !suffix.is_empty() && name.ends_with(&suffix.to_lowercase())
}

/// Whether a shortcut's `target` is our executable (`exe_name`, file name only): AppGroup's own pins
/// use the same quoted-name arguments and must be left alone.
pub fn targets_exe(target: &str, exe_name: &str) -> bool {
    Path::new(target).file_name().is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case(exe_name))
}

/// Startup repair (Q31): every pinned shortcut of ours in `dir` whose group is in `groups`
/// (name, colour icon) is pointed back at the colour icon when it still shows the grayscale one,
/// otherwise reported once to `notify` so the taskbar re-reads it. Returns how many were rewritten.
pub fn repair_pins(dir: &Path, exe_name: &str, suffix: &str, groups: &[(String, PathBuf)], notify: &mut dyn FnMut(&Path)) -> usize {
    let mut fixed = 0;
    for lnk in shortcuts_in(dir) {
        let Ok(info) = read_lnk(&lnk) else { continue };
        let Some((_, icon)) = groups.iter().find(|(name, _)| args_match(&info.args, name)) else { continue };
        if !targets_exe(&info.target, exe_name) {
            continue;
        }
        if is_bw_icon(&info.icon_path, suffix) && icon.is_file() {
            match point_icon(&lnk, icon, notify) {
                Ok(_) => fixed += 1,
                Err(e) => eprintln!("repair pinned icon {}: {e}", lnk.display()),
            }
        } else {
            notify(&lnk);
        }
    }
    fixed
}

/// Asks the shell to re-read a single icon or shortcut file.
pub fn refresh_item(path: &Path) {
    if path.as_os_str().is_empty() || !path.exists() {
        return;
    }
    let wide: Vec<u16> = path.to_string_lossy().encode_utf16().chain(std::iter::once(0)).collect();
    // SAFETY: NUL-terminated path that lives across the call.
    unsafe { SHChangeNotify(SHCNE_UPDATEITEM, SHCNF_PATHW | SHCNF_FLUSH, Some(wide.as_ptr().cast()), None) };
}

/// Asks the shell to re-read icons (taskbar refresh without restarting Explorer).
pub fn refresh_shell_icons() {
    // SAFETY: Global shell notification without item pointers.
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_FLUSH, None, None) };
}
