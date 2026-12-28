//! Item context menu: Open, Run as Administrator, Open File Location, separator, Edit this Group, Launch All.

use std::cell::RefCell;

use windows::core::PCWSTR;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, TrackPopupMenu, MF_SEPARATOR, MF_STRING, TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTBUTTON,
};

use super::actions::{post, Action, MenuCommand};
use super::window_state::{MenuLabels, PopupWindow};

/// Menu rows in order; `None` is the separator. Command ids start at 1.
pub fn entries(labels: &MenuLabels, running: bool) -> Vec<Option<(String, MenuCommand)>> {
    let mut rows = vec![Some((labels.open.clone(), MenuCommand::Open))];
    if running {
        rows.push(Some((labels.new_instance.clone(), MenuCommand::NewInstance)));
    }
    rows.extend([
        Some((labels.run_as_admin.clone(), MenuCommand::RunAsAdmin)),
        Some((labels.open_location.clone(), MenuCommand::OpenLocation)),
        None,
        Some((labels.edit_group.clone(), MenuCommand::EditGroup)),
    ]);
    if let Some(launch_all) = &labels.launch_all {
        rows.push(Some((launch_all.clone(), MenuCommand::LaunchAll)));
    }
    rows
}

fn track(hwnd: HWND, rows: &[Option<(String, MenuCommand)>], at: (i32, i32)) -> Option<MenuCommand> {
    // SAFETY: Menu created, shown modally and destroyed here; strings outlive AppendMenuW.
    unsafe {
        let menu = CreatePopupMenu().ok()?;
        for (i, row) in rows.iter().enumerate() {
            match row {
                Some((text, _)) => {
                    let w: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
                    let _ = AppendMenuW(menu, MF_STRING, i + 1, PCWSTR(w.as_ptr()));
                }
                None => {
                    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
                }
            }
        }
        let picked = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY, at.0, at.1, 0, hwnd, None).0 as usize;
        let _ = DestroyMenu(menu);
        rows.get(picked.checked_sub(1)?)?.as_ref().map(|(_, c)| *c)
    }
}

/// Shows the menu for item `index` outside any state borrow, then queues the picked command.
pub fn run_menu(hwnd: HWND, cell: &RefCell<PopupWindow>, index: usize, at: (i32, i32)) {
    let Ok((rows, token)) = cell.try_borrow_mut().map(|mut w| {
        w.menu_open = true;
        (entries(&w.menu, w.slots.get(index).is_some_and(|s| s.window.is_some())), w.token)
    }) else {
        return;
    };
    // The hover preview must not cover the menu
    post(Action::Hover { token, index: None });
    let picked = track(hwnd, &rows, at);
    if let Ok(mut w) = cell.try_borrow_mut() {
        w.menu_open = false;
        w.invalidate();
    }
    if let Some(command) = picked {
        post(Action::Menu { token, index, command });
    }
}
