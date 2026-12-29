//! The modal loop: shows the menu, takes mouse and keyboard, returns what happened. No timers:
//! focus loss arrives as a foreground event, outside clicks through the mouse capture.

use std::cell::Cell;

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, ReleaseCapture, SetCapture, VIRTUAL_KEY, VK_APPS, VK_DOWN, VK_END, VK_ESCAPE, VK_F10, VK_F4, VK_HOME,
    VK_MENU, VK_RETURN, VK_SPACE, VK_UP,
};
use windows::Win32::UI::WindowsAndMessaging::*;

use super::model::{Key, Step};
use super::window::{apply, Menu, Outcome, WM_MENU_CANCEL};

thread_local! {
    /// (menu window, the foreground window it opened over); zero when no menu is open.
    static OPEN: Cell<(isize, isize)> = const { Cell::new((0, 0)) };
}

/// One menu per thread: a second request while one is open is refused.
pub fn is_open() -> bool {
    OPEN.with(Cell::get).0 != 0
}

unsafe extern "system" fn on_foreground(_: HWINEVENTHOOK, _: u32, _: HWND, _: i32, _: i32, _: u32, _: u32) {
    let (menu, expected) = OPEN.with(Cell::get);
    // The current foreground, not the event's: an event queued before opening is stale
    if lost_focus(menu, expected, GetForegroundWindow().0 as isize) {
        let _ = PostMessageW(HWND(menu as *mut _), WM_MENU_CANCEL, WPARAM(0), LPARAM(0));
    }
}

/// Whether foreground window `now` means the menu opened over `expected` should close.
fn lost_focus(menu: isize, expected: isize, now: isize) -> bool {
    menu != 0 && now != 0 && now != expected && now != menu
}

fn down(key: VIRTUAL_KEY) -> bool {
    // SAFETY: Plain key state query.
    unsafe { GetKeyState(i32::from(key.0)) < 0 }
}

/// Whether a key press opened the menu (its first item is then preselected, as Windows does).
fn opened_by_key() -> bool {
    [VK_RETURN, VK_SPACE, VK_APPS, VK_F10].into_iter().any(down)
}

/// The keys that are not text; `WM_CHAR` delivers letters.
fn key(code: usize) -> Option<Key> {
    Some(match VIRTUAL_KEY(code as u16) {
        VK_UP => Key::Up,
        VK_DOWN => Key::Down,
        VK_HOME => Key::Home,
        VK_END => Key::End,
        VK_RETURN => Key::Enter,
        VK_ESCAPE => Key::Escape,
        _ => return None,
    })
}

/// Menu keys that close an open menu, as in Windows.
fn closes(code: usize) -> bool {
    [VK_MENU, VK_F10, VK_APPS, VK_F4].contains(&VIRTUAL_KEY(code as u16))
}

fn decide(menu: &Menu, key: Key) -> Step {
    menu.state.try_borrow_mut().map_or(Step::Nothing, |mut s| s.machine.key(key))
}

/// Keyboard messages of the whole thread belong to the menu; true when `msg` was one.
fn keyboard(hwnd: HWND, menu: &Menu, msg: &MSG) -> bool {
    let step = match msg.message {
        WM_KEYDOWN | WM_SYSKEYDOWN => match key(msg.wParam.0) {
            Some(k) => decide(menu, k),
            None if closes(msg.wParam.0) => Step::Close,
            None => {
                // SAFETY: Produces the WM_CHAR of this very message.
                unsafe {
                    let _ = TranslateMessage(msg);
                }
                Step::Nothing
            }
        },
        WM_CHAR | WM_SYSCHAR => match char::from_u32(msg.wParam.0 as u32).filter(|c| !c.is_control() && *c != ' ') {
            Some(c) => decide(menu, Key::Char(c)),
            None => Step::Nothing,
        },
        WM_KEYUP | WM_SYSKEYUP | WM_DEADCHAR | WM_SYSDEADCHAR => Step::Nothing,
        // The window behind must not scroll away under the menu
        WM_MOUSEWHEEL | WM_MOUSEHWHEEL => Step::Nothing,
        _ => return false,
    };
    apply(hwnd, menu, step, (0, 0));
    true
}

/// Shows `hwnd` over `owner` and pumps messages until the menu ends.
pub fn run(owner: HWND, hwnd: HWND, menu: &Menu) -> Outcome {
    // SAFETY: Show/capture/hook on our own window, all undone before returning; the standard message
    // loop with keyboard messages taken out.
    unsafe {
        OPEN.with(|o| o.set((hwnd.0 as isize, GetForegroundWindow().0 as isize)));
        let selected = {
            let mut s = menu.state.borrow_mut();
            if opened_by_key() {
                s.machine.select_first();
            }
            if s.present(hwnd).is_err() {
                menu.done.set(Some(Outcome::Dismissed));
            }
            s.machine.selected
        };
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        SetCapture(hwnd);
        let hook = SetWinEventHook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, None, Some(on_foreground), 0, 0, WINEVENT_OUTOFCONTEXT);
        menu.tree.opened(selected);
        let mut msg = MSG::default();
        while menu.done.get().is_none() && IsWindow(hwnd).as_bool() && IsWindow(owner).as_bool() {
            let got = GetMessageW(&mut msg, None, 0, 0).0;
            if got <= 0 {
                if got == 0 {
                    // Leave the quit request for the outer loop
                    PostQuitMessage(msg.wParam.0 as i32);
                }
                break;
            }
            if !keyboard(hwnd, menu, &msg) {
                DispatchMessageW(&msg);
            }
        }
        let outcome = menu.done.get().unwrap_or(Outcome::Dismissed);
        menu.done.set(Some(outcome));
        let _ = UnhookWinEvent(hook);
        OPEN.with(|o| o.set((0, 0)));
        let _ = ReleaseCapture();
        outcome
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_another_foreground_window_closes_the_menu() {
        let lost = super::lost_focus;
        assert!(lost(1, 2, 3));
        assert!(!lost(1, 2, 2) && !lost(1, 2, 1) && !lost(1, 2, 0) && !lost(0, 2, 3));
    }
}
