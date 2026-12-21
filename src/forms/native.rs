//! Native modal UI a screen can ask for: popup menu, file dialogs, message boxes, opening a path.

use std::path::PathBuf;

use windows::core::{Interface, PCWSTR};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_INPROC_SERVER};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{
    FileOpenDialog, FileSaveDialog, IFileDialog, IFileOpenDialog, IFileSaveDialog, IShellItem, ShellExecuteW,
    FOS_ALLOWMULTISELECT, FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, SIGDN_FILESYSPATH,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, MessageBoxW, TrackPopupMenu, IDYES, MB_ICONINFORMATION,
    MB_ICONWARNING, MB_OK, MB_YESNO, MF_STRING, SW_SHOWNORMAL, TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTBUTTON,
};

use super::screen::FileFilter;

const PATTERN_SEPARATOR: &str = ";";
const OPEN_VERB: &str = "open";

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Shows a popup menu at screen point `at`; returns the picked row.
pub fn track_menu(hwnd: HWND, items: &[String], at: (i32, i32)) -> Option<usize> {
    // SAFETY: Menu created, shown modally and destroyed here; strings outlive AppendMenuW.
    unsafe {
        let menu = CreatePopupMenu().ok()?;
        for (i, text) in items.iter().enumerate() {
            let w = wide(text);
            let _ = AppendMenuW(menu, MF_STRING, i + 1, PCWSTR(w.as_ptr()));
        }
        let picked = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY, at.0, at.1, 0, hwnd, None).0 as usize;
        let _ = DestroyMenu(menu);
        picked.checked_sub(1)
    }
}

fn path_of(item: &IShellItem) -> Option<PathBuf> {
    // SAFETY: The returned string is copied, then freed.
    unsafe {
        let raw = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let path = raw.to_string().ok().map(PathBuf::from);
        CoTaskMemFree(Some(raw.0 as *const _));
        path
    }
}

fn apply_filter(dialog: &IFileDialog, filter: &FileFilter) -> windows::core::Result<()> {
    if filter.patterns.is_empty() {
        return Ok(());
    }
    let (label, spec) = (wide(&filter.label), wide(&filter.patterns.join(PATTERN_SEPARATOR)));
    let specs = [COMDLG_FILTERSPEC { pszName: PCWSTR(label.as_ptr()), pszSpec: PCWSTR(spec.as_ptr()) }];
    // SAFETY: The strings outlive the call (the dialog copies them).
    unsafe { dialog.SetFileTypes(&specs) }
}

/// File-open (or folder pick) dialog; empty when cancelled.
pub fn open_files(hwnd: HWND, filter: &FileFilter, multi: bool, folders: bool) -> Vec<PathBuf> {
    // SAFETY: In-process COM dialog on this STA thread.
    let run = || -> windows::core::Result<Vec<PathBuf>> {
        unsafe {
            let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
            let mut options = dialog.GetOptions()? | FOS_FORCEFILESYSTEM | FOS_FILEMUSTEXIST;
            if multi {
                options |= FOS_ALLOWMULTISELECT;
            }
            if folders {
                options |= FOS_PICKFOLDERS;
            } else {
                apply_filter(&dialog.cast()?, filter)?;
            }
            dialog.SetOptions(options)?;
            dialog.Show(hwnd)?;
            let results = dialog.GetResults()?;
            let count = results.GetCount()?;
            Ok((0..count).filter_map(|i| results.GetItemAt(i).ok()).filter_map(|item| path_of(&item)).collect())
        }
    };
    run().unwrap_or_default()
}

/// File-save dialog with a suggested name; `None` when cancelled.
pub fn save_file(hwnd: HWND, filter: &FileFilter, name: &str) -> Option<PathBuf> {
    let name_w = wide(name);
    // SAFETY: In-process COM dialog on this STA thread; strings outlive the calls.
    unsafe {
        let dialog: IFileSaveDialog = CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        apply_filter(&dialog.cast().ok()?, filter).ok()?;
        dialog.SetFileName(PCWSTR(name_w.as_ptr())).ok()?;
        if let Some(ext) = filter.patterns.first().and_then(|p| p.rsplit('.').next()) {
            let ext_w = wide(ext);
            let _ = dialog.SetDefaultExtension(PCWSTR(ext_w.as_ptr()));
        }
        dialog.Show(hwnd).ok()?;
        path_of(&dialog.GetResult().ok()?)
    }
}

pub fn confirm(hwnd: HWND, title: &str, body: &str) -> bool {
    let (t, b) = (wide(title), wide(body));
    // SAFETY: Modal message box owned by our window.
    unsafe { MessageBoxW(hwnd, PCWSTR(b.as_ptr()), PCWSTR(t.as_ptr()), MB_YESNO | MB_ICONWARNING) == IDYES }
}

pub fn message(hwnd: HWND, title: &str, body: &str) {
    let (t, b) = (wide(title), wide(body));
    // SAFETY: Modal message box owned by our window.
    unsafe {
        MessageBoxW(hwnd, PCWSTR(b.as_ptr()), PCWSTR(t.as_ptr()), MB_OK | MB_ICONINFORMATION);
    }
}

/// Opens a file, folder or URL with its default handler.
pub fn open_path(target: &str) {
    let (verb, file) = (wide(OPEN_VERB), wide(target));
    // SAFETY: Strings outlive the call.
    unsafe {
        ShellExecuteW(None, PCWSTR(verb.as_ptr()), PCWSTR(file.as_ptr()), None, None, SW_SHOWNORMAL);
    }
}
