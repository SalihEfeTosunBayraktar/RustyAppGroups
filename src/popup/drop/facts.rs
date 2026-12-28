//! What Windows knows about an item: how it would take files and which types it declares.
//! Registry and shell reads only; called off the UI thread.

use std::collections::BTreeSet;
use std::path::Path;

use windows::core::PCWSTR;
use windows::Win32::Storage::EnhancedStorage::PKEY_Link_TargetParsingPath;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::System::Registry::{HKEY_CLASSES_ROOT, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
use windows::Win32::UI::Shell::{IShellItem2, SHAssocEnumHandlers, SHCreateItemFromParsingName, ASSOC_FILTER_NONE};

use super::registry::{wide, Key};
use super::support::{AppKind, Facts};
use crate::popup::items::{is_exe, is_lnk};
use crate::shell::lnk::LnkInfo;

const APPS_FOLDER: &str = "shell:appsfolder\\";
const PACKAGES: &str = r"Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\Repository\Packages";
const REGISTERED: &str = r"SOFTWARE\RegisteredApplications";
pub const EXPLORER: &str = "explorer.exe";

fn file_name(path: &str) -> String {
    Path::new(path).file_name().map_or_else(String::new, |n| n.to_string_lossy().to_lowercase())
}

/// The program named by a `shell\...\command` line: quoted, or up to `.exe`.
pub fn command_exe(command: &str) -> Option<String> {
    let text = command.trim();
    let exe = match text.strip_prefix('"') {
        Some(rest) => rest.split('"').next()?,
        None => {
            let end = text.to_ascii_lowercase().find(".exe")? + ".exe".len();
            text.get(..end)?
        }
    };
    Some(file_name(exe)).filter(|n| !n.is_empty())
}

fn command_of(key_path: &str) -> Option<String> {
    command_exe(&Key::open(HKEY_CLASSES_ROOT, key_path)?.text("")?)
}

/// `.ext` value names of the file associations each registered application claims, for `exe`.
fn registered_types(exe: &str, out: &mut BTreeSet<String>) {
    for root in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
        let Some(list) = Key::open(root, REGISTERED) else { continue };
        for name in list.names(true) {
            let Some(path) = list.text(&name) else { continue };
            let Some(assoc) = Key::open(root, &format!(r"{path}\FileAssociations")) else { continue };
            let types = assoc.names(true);
            let ours = types.iter().any(|ext| {
                let progid = assoc.text(ext).unwrap_or_default();
                command_of(&format!(r"{progid}\shell\open\command")).as_deref() == Some(exe)
            });
            if ours {
                out.extend(types.iter().map(|t| t.to_lowercase()));
            }
        }
    }
}

fn win32_declared(exe: &str) -> Option<BTreeSet<String>> {
    let mut out = BTreeSet::new();
    if let Some(key) = Key::open(HKEY_CLASSES_ROOT, &format!(r"Applications\{exe}\SupportedTypes")) {
        out.extend(key.names(true).iter().filter(|n| !n.is_empty()).map(|n| n.to_lowercase()));
    }
    registered_types(exe, &mut out);
    (!out.is_empty()).then_some(out)
}

/// The file types in a package's manifest; `None` when the package is not found.
fn packaged_declared(aumid: &str) -> Option<BTreeSet<String>> {
    let (family, app) = aumid.split_once('!')?;
    let (name, publisher) = family.rsplit_once('_')?;
    let (prefix, suffix) = (format!("{name}_").to_lowercase(), format!("_{publisher}").to_lowercase());
    let packages = Key::open(HKEY_CURRENT_USER, PACKAGES)?;
    let full = packages.names(false).into_iter().find(|k| {
        let k = k.to_lowercase();
        k.starts_with(&prefix) && k.ends_with(&suffix)
    })?;
    Key::open(HKEY_CURRENT_USER, &format!(r"{PACKAGES}\{full}\{app}"))?;
    let types = Key::open(HKEY_CURRENT_USER, &format!(r"{PACKAGES}\{full}\{app}\Capabilities\FileAssociations"));
    Some(types.map(|k| k.names(true).iter().map(|n| n.to_lowercase()).collect()).unwrap_or_default())
}

/// Programs registered on folders' context menus take a folder.
fn takes_folders(exe: &str) -> bool {
    let Some(verbs) = Key::open(HKEY_CLASSES_ROOT, r"Directory\shell") else { return false };
    verbs.names(false).iter().any(|v| command_of(&format!(r"Directory\shell\{v}\command")).as_deref() == Some(exe))
}

/// File names of the programs Windows offers for `ext`.
pub fn handlers(ext: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let ext_w = wide(ext);
    // SAFETY: NUL-terminated extension; each handler and its name are released here.
    unsafe {
        let Ok(list) = SHAssocEnumHandlers(PCWSTR(ext_w.as_ptr()), ASSOC_FILTER_NONE) else { return out };
        loop {
            let (mut slot, mut fetched) = ([None], 0u32);
            if list.Next(&mut slot, Some(&mut fetched)).is_err() || fetched == 0 {
                return out;
            }
            let Some(handler) = slot[0].take() else { return out };
            if let Ok(name) = handler.GetName() {
                out.insert(file_name(&name.to_string().unwrap_or_default()));
                CoTaskMemFree(Some(name.0 as *const _));
            }
        }
    }
}

/// The exe behind a desktop app's `shell:AppsFolder` entry.
fn apps_folder_target(aumid: &str) -> Option<String> {
    let name = wide(&format!("shell:AppsFolder\\{aumid}"));
    // SAFETY: NUL-terminated name; the returned string is freed.
    unsafe {
        let item: IShellItem2 = SHCreateItemFromParsingName(PCWSTR(name.as_ptr()), None).ok()?;
        let path = item.GetString(&PKEY_Link_TargetParsingPath).ok()?;
        let text = path.to_string().ok();
        CoTaskMemFree(Some(path.0 as *const _));
        text
    }
}

fn program(exe: String, args: String, dir: Option<String>, refused: &[String]) -> AppKind {
    let name = file_name(&exe);
    if !is_exe(&exe) || refused.iter().any(|r| r.eq_ignore_ascii_case(&name)) {
        return AppKind::Refused;
    }
    AppKind::Program { exe, args, dir }
}

fn packaged_or_desktop(aumid: &str, args: &str, refused: &[String]) -> AppKind {
    if aumid.contains('!') {
        return AppKind::Packaged { aumid: aumid.to_string() };
    }
    apps_folder_target(aumid).map_or(AppKind::Refused, |exe| program(exe, args.to_string(), None, refused))
}

fn apps_folder_id(text: &str) -> Option<&str> {
    let text = text.trim();
    let head = text.get(..APPS_FOLDER.len())?;
    head.eq_ignore_ascii_case(APPS_FOLDER).then(|| &text[APPS_FOLDER.len()..]).filter(|id| !id.is_empty())
}

/// How the item at `path` (with its own `args`) takes files; `read` reads a `.lnk`.
pub fn kind(path: &str, args: &str, refused: &[String], read: impl Fn(&Path) -> Option<LnkInfo>) -> AppKind {
    if let Some(aumid) = apps_folder_id(path) {
        return packaged_or_desktop(aumid, args, refused);
    }
    if is_exe(path) {
        return program(path.to_string(), args.to_string(), None, refused);
    }
    let Some(info) = is_lnk(path).then(|| read(Path::new(path))).flatten() else { return AppKind::Refused };
    if let Some(aumid) = apps_folder_id(&info.args) {
        return packaged_or_desktop(aumid, args, refused);
    }
    let both = [info.args.trim(), args.trim()].iter().filter(|a| !a.is_empty()).copied().collect::<Vec<_>>().join(" ");
    let dir = Some(info.working_dir).filter(|d| !d.is_empty());
    program(info.target, both, dir, refused)
}

/// The declarations of `kind`; `handles` is filled per extension by the caller.
pub fn declared(kind: &AppKind) -> Facts {
    match kind {
        AppKind::Program { exe, .. } => {
            let name = file_name(exe);
            // Explorer runs a file it is given, so it takes folders only
            if name == EXPLORER {
                return Facts { declared: Some(BTreeSet::new()), handles: BTreeSet::new(), folders: true };
            }
            Facts { declared: win32_declared(&name), handles: BTreeSet::new(), folders: takes_folders(&name) }
        }
        AppKind::Packaged { aumid } => Facts { declared: packaged_declared(aumid), ..Facts::default() },
        AppKind::Refused => Facts::default(),
    }
}

/// The name `handlers` would list this program under.
pub fn handler_name(kind: &AppKind) -> Option<String> {
    match kind {
        AppKind::Program { exe, .. } => Some(file_name(exe)).filter(|n| n != EXPLORER),
        _ => None,
    }
}
