//! Dismissing a popup Windows refused to focus: it gets no keys and no deactivation, so Esc and
//! presses outside it are polled until it has the focus.

use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VIRTUAL_KEY, VK_ESCAPE, VK_LBUTTON, VK_MBUTTON, VK_RBUTTON};
use windows::Win32::UI::WindowsAndMessaging::{GetCursorPos, GetForegroundWindow, GetWindowThreadProcessId, KillTimer, SetTimer, WindowFromPoint};

use super::guard::DismissWatch;
use super::manager::PopupManager;
use super::window_input::DISMISS_TIMER;

/// Down now or pressed since the last query, so a tap between two polls counts.
fn pressed(key: VIRTUAL_KEY) -> bool {
    // SAFETY: Plain key state query.
    unsafe { GetAsyncKeyState(i32::from(key.0)) != 0 }
}

/// The cursor is over a window of this app (the popup, its preview or menu).
fn over_own_window() -> bool {
    let (mut pt, mut pid) = (POINT::default(), 0);
    // SAFETY: Plain cursor and window queries.
    unsafe {
        let _ = GetCursorPos(&mut pt);
        GetWindowThreadProcessId(WindowFromPoint(pt), Some(&mut pid));
        pid == GetCurrentProcessId()
    }
}

impl PopupManager {
    pub(super) fn watch_dismiss(&mut self, hwnd: HWND) {
        self.dismiss = DismissWatch::default();
        // SAFETY: Timer on our own popup window; it dies with the window.
        unsafe { SetTimer(hwnd, DISMISS_TIMER, self.shared.cfg.app.animation.focus_poll_ms, None) };
    }

    pub(super) fn on_dismiss_poll(&mut self, token: u64) {
        // SAFETY: Plain foreground query.
        let fg = unsafe { GetForegroundWindow() }.0 as isize;
        if self.in_chain(fg) {
            if let Some(open) = self.chain.iter().find(|o| o.token == token) {
                // SAFETY: Our own timer.
                let _ = unsafe { KillTimer(open.hwnd, DISMISS_TIMER) };
            }
            return;
        }
        // Every key is queried each time: that clears its "pressed since" mark
        let esc = pressed(VK_ESCAPE);
        let button = [VK_LBUTTON, VK_RBUTTON, VK_MBUTTON].map(pressed).contains(&true);
        let dismissed = self.dismiss.step(esc, button, over_own_window());
        if dismissed && !self.chain.is_empty() && !self.menu_open() && !self.dragging() {
            crate::diagnostics::note("popup without focus closed by Esc or an outside click");
            self.close_unless_dragging();
        }
    }
}
