//! Context menus of the tray icons.

use windows::Win32::Foundation::{HWND, LPARAM, POINT, WPARAM};
use windows::Win32::UI::Shell::{Shell_NotifyIconGetRect, NOTIFYICONIDENTIFIER};
use windows::Win32::UI::WindowsAndMessaging::{GetCursorPos, PostMessageW, SetForegroundWindow, WM_NULL};

use crate::config::{ConfigBundle, Locale};
use crate::menu;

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

/// The rows as the app's menu draws them; Exit stands apart at the end.
pub fn entries(items: &[(usize, String)]) -> Vec<menu::Entry> {
    items
        .iter()
        .flat_map(|(command, label)| {
            let icon = match *command {
                CMD_SHOW => "show",
                CMD_EXIT => "exit",
                CMD_EDIT => "edit",
                _ => "launch_all",
            };
            (*command == CMD_EXIT).then_some(None).into_iter().chain([menu::item(label.clone(), icon)])
        })
        .collect()
}

/// The command of row `row` of `entries(items)`.
pub fn command_at(items: &[(usize, String)], row: usize) -> Option<usize> {
    let at = entries(items).iter().take(row).flatten().count();
    items.get(at).map(|(command, _)| *command)
}

/// Whether `(x, y)` is on our tray icon `uid`.
fn on_icon(hwnd: HWND, uid: u32, (x, y): (i32, i32)) -> bool {
    let id = NOTIFYICONIDENTIFIER { cbSize: std::mem::size_of::<NOTIFYICONIDENTIFIER>() as u32, hWnd: hwnd, uID: uid, ..Default::default() };
    // SAFETY: Sized identifier of our own icon.
    unsafe { Shell_NotifyIconGetRect(&id) }.is_ok_and(|r| x >= r.left && x < r.right && y >= r.top && y < r.bottom)
}

/// Shows the menu of icon `uid` at the cursor and returns the chosen command.
pub fn track(hwnd: HWND, uid: u32, items: &[(usize, String)], cfg: &ConfigBundle, dark: bool) -> Option<usize> {
    loop {
        let mut pt = POINT::default();
        // SAFETY: Plain cursor query, then foreground for our own window so that the menu gets the
        // keyboard and closes on a click elsewhere.
        unsafe {
            let _ = GetCursorPos(&mut pt);
            let _ = SetForegroundWindow(hwnd);
        }
        let outcome = menu::show(hwnd, cfg, &entries(items), menu::Anchor::Above(pt.x, pt.y), dark);
        // SAFETY: As after a system tray menu, so the next one opens properly.
        unsafe {
            let _ = PostMessageW(hwnd, WM_NULL, WPARAM(0), LPARAM(0));
        }
        match outcome {
            menu::Outcome::Picked(row) => return command_at(items, row),
            // A right click on the icon again: open anew there
            menu::Outcome::RightOutside(x, y) if on_icon(hwnd, uid, (x, y)) => {}
            _ => return None,
        }
    }
}
