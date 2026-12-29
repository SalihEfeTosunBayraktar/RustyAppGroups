//! Taskbar peek (Q27): a popup opened by hovering the group button, shown without taking focus.
//! It becomes a normal popup when it is activated (clicked) or its taskbar button is clicked.

use super::foreground::activate;
use super::manager::PopupManager;
use crate::process::ClickPoint;

impl PopupManager {
    /// Opens `group` as a peek unless a popup is open or still closing. It skips the click guard's
    /// re-request window: that window swallows a click's echo, and would swallow a hover that
    /// returns to the button within it (the peek then never came back until the cursor left).
    pub fn peek(&mut self, group: &str, at: (i32, i32)) {
        if !self.chain.is_empty() || !self.guard.is_idle() {
            return;
        }
        self.peek = true;
        self.open_root(group, Some(ClickPoint { x: at.0, y: at.1 }));
        if self.chain.is_empty() {
            self.peek = false;
        }
    }

    /// Closes the popup only while it is still a peek; its content fades out during the slide-out.
    pub fn hide_peek(&mut self) {
        if !self.peek || self.chain.is_empty() {
            return;
        }
        let ms = self.shared.cfg.app.popup_view.peek.hide_fade_ms;
        if let Ok(mut w) = self.chain[0].cell.try_borrow_mut() {
            w.fade_out = Some((std::time::Instant::now(), ms));
        }
        self.close_chain();
    }

    /// `(peek_open, normal_open)`.
    pub fn peek_status(&self) -> (bool, bool) {
        let open = !self.chain.is_empty();
        (open && self.peek, open && !self.peek)
    }

    /// A click request for the peeked group activates the peek instead of toggling it.
    pub(super) fn promote_peek(&mut self, group: &str) -> bool {
        let was_peek = std::mem::replace(&mut self.peek, false);
        let Some(root) = self.chain.first().filter(|_| was_peek) else { return false };
        if root.group_name.to_lowercase() != group.to_lowercase() {
            return false;
        }
        let hwnd = root.hwnd;
        activate(hwnd);
        self.watch_dismiss(hwnd);
        true
    }

    /// The root popup was activated (clicked): it is a normal popup from now on.
    pub(super) fn on_activated(&mut self, token: u64) {
        if self.chain.first().is_some_and(|o| o.token == token) {
            self.peek = false;
        }
    }
}
