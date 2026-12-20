//! Native context menus for the tray icons.

use windows::core::PCWSTR;
use windows::Win32::Foundation::{HWND, LPARAM, POINT, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, GetCursorPos, PostMessageW, SetForegroundWindow, TrackPopupMenuEx,
    MF_STRING, TPM_BOTTOMALIGN, TPM_RETURNCMD, TPM_RIGHTALIGN, TPM_RIGHTBUTTON, WM_NULL,
};

use crate::config::Locale;

const CMD_SHOW: usize = 1;
const CMD_EXIT: usize = 2;
const CMD_EDIT: usize = 3;
const CMD_LAUNCH_ALL: usize = 4;

/// What the user picked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrayAction {
    ShowMain,
    Exit,
    EditGroup(String),
    LaunchAll(String),
}

/// Menu entries of the main icon, in order.
pub fn main_items(locale: &Locale) -> Vec<(usize, String)> {
    vec![(CMD_SHOW, locale.format("tray.show", &[])), (CMD_EXIT, locale.format("tray.exit", &[]))]
}

/// Menu entries of a group icon, in order.
pub fn group_items(locale: &Locale) -> Vec<(usize, String)> {
    vec![
        (CMD_EDIT, locale.format("tray.edit_group", &[])),
        (CMD_LAUNCH_ALL, locale.format("tray.launch_all", &[])),
    ]
}

/// Maps a menu command to an action; `group_id` is `Some` for group icons.
pub fn action_for(command: usize, group_id: Option<&str>) -> Option<TrayAction> {
    match (command, group_id) {
        (CMD_SHOW, None) => Some(TrayAction::ShowMain),
        (CMD_EXIT, None) => Some(TrayAction::Exit),
        (CMD_EDIT, Some(id)) => Some(TrayAction::EditGroup(id.to_string())),
        (CMD_LAUNCH_ALL, Some(id)) => Some(TrayAction::LaunchAll(id.to_string())),
        _ => None,
    }
}

/// Shows the menu at the cursor and returns the chosen command.
pub fn track(hwnd: HWND, items: &[(usize, String)]) -> Option<usize> {
    // SAFETY: standard popup-menu sequence on our own window; the menu is destroyed before returning.
    unsafe {
        let menu = CreatePopupMenu().ok()?;
        for (id, label) in items {
            let wide: Vec<u16> = label.encode_utf16().chain([0]).collect();
            let _ = AppendMenuW(menu, MF_STRING, *id, PCWSTR(wide.as_ptr()));
        }
        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let _ = SetForegroundWindow(hwnd);
        let flags = TPM_RIGHTALIGN | TPM_BOTTOMALIGN | TPM_RIGHTBUTTON | TPM_RETURNCMD;
        let picked = TrackPopupMenuEx(menu, flags.0, pt.x, pt.y, hwnd, None);
        // Documented requirement so the menu dismisses on an outside click
        let _ = PostMessageW(hwnd, WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(menu);
        let id = picked.0 as usize;
        (id != 0).then_some(id)
    }
}
