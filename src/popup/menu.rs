//! Item context menu: Open, Run as Administrator, Open File Location, separator, Edit this Group, Launch All.

use std::cell::RefCell;

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::IsWindow;

use super::actions::{post, Action, MenuCommand};
use super::window_state::{MenuLabels, PopupWindow};
use crate::menu;

/// Menu rows in order; `None` is the separator.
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

fn icon(command: MenuCommand) -> &'static str {
    match command {
        MenuCommand::Open => "open",
        MenuCommand::NewInstance => "new_instance",
        MenuCommand::RunAsAdmin => "admin",
        MenuCommand::OpenLocation => "open_location",
        MenuCommand::EditGroup => "edit",
        MenuCommand::LaunchAll => "launch_all",
    }
}

/// The rows as the app's menu draws them.
pub fn drawn(rows: &[Option<(String, MenuCommand)>]) -> Vec<menu::Entry> {
    rows.iter().map(|row| row.as_ref().and_then(|(text, c)| menu::item(text.clone(), icon(*c)))).collect()
}

/// Shows the menu for item `index` outside any state borrow, then queues the picked command.
pub fn run_menu(hwnd: HWND, cell: &RefCell<PopupWindow>, index: usize, at: (i32, i32)) {
    let Ok((rows, token, shared, dark)) = cell.try_borrow_mut().map(|mut w| {
        w.menu_open = true;
        (entries(&w.menu, w.slots.get(index).is_some_and(|s| s.window.is_some())), w.token, w.shared.clone(), w.theme.dark)
    }) else {
        return;
    };
    // The hover preview must not cover the menu
    post(Action::Hover { token, index: None });
    let picked = match menu::show(hwnd, &shared.cfg, &drawn(&rows), menu::Anchor::at(at.0, at.1), dark) {
        menu::Outcome::Picked(row) => rows.get(row).and_then(Option::as_ref).map(|(_, c)| *c),
        _ => None,
    };
    // The popup may have been closed while the menu was up; its state is gone with it
    // SAFETY: Plain handle check.
    if !unsafe { IsWindow(hwnd) }.as_bool() {
        return;
    }
    if let Ok(mut w) = cell.try_borrow_mut() {
        w.menu_open = false;
        w.invalidate();
    }
    if let Some(command) = picked {
        post(Action::Menu { token, index, command });
    }
}
