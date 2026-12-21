//! Popup side of the hover preview (Q21): reports hover changes and arms the preview delay timer.

use windows::Win32::UI::WindowsAndMessaging::{KillTimer, SetTimer};

use super::actions::{post, Action};
use super::draw::Hit;
use super::window_state::PopupWindow;

pub const HOVER_TIMER: usize = 4;

impl PopupWindow {
    /// The hovered cell while no button is down and nothing is dragged.
    fn hovered_cell(&self) -> Option<usize> {
        match (self.hover, self.drag, self.pressed) {
            (Some(Hit::Cell(i)), None, None) => Some(i),
            _ => None,
        }
    }

    /// Call after `hover` changed: restarts the delay for the new cell and tells the manager.
    pub(super) fn hover_changed(&mut self) {
        let index = self.hovered_cell();
        // SAFETY: Timer on our own window.
        unsafe {
            let _ = KillTimer(self.hwnd, HOVER_TIMER);
            if index.is_some() && self.preview_enabled {
                SetTimer(self.hwnd, HOVER_TIMER, self.shared.cfg.app.popup_view.preview.hover_delay_ms, None);
            }
        }
        post(Action::Hover { token: self.token, index });
    }

    /// The delay passed: ask for the preview of the still hovered cell.
    pub(super) fn hover_due(&mut self) {
        // SAFETY: Our own timer.
        unsafe {
            let _ = KillTimer(self.hwnd, HOVER_TIMER);
        }
        if let Some(index) = self.hovered_cell() {
            post(Action::HoverDue { token: self.token, index });
        }
    }
}
