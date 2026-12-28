//! The popup's side of a file drag: what is highlighted, which item takes the drop, and closing
//! once a drag that left has ended. The reorder drag is plain mouse input and never comes here.

use std::path::PathBuf;

use windows::Win32::Foundation::POINT;
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_RBUTTON};
use windows::Win32::UI::WindowsAndMessaging::KillTimer;

use super::paint::DropView;
use super::support::Support;
use crate::popup::actions::{post, Action};
use crate::popup::draw::Hit;
use crate::popup::window_state::PopupWindow;

pub const LEAVE_TIMER: usize = 13;

#[derive(Debug, Default)]
pub struct DropState {
    pub files: Vec<PathBuf>,
    /// By item path; missing while the lookup runs (shown and treated as unknown).
    pub states: Vec<(String, Support)>,
    /// The item the pointer is on and would take the files.
    pub over: Option<usize>,
    /// The drag left the window; the popup closes if it ends outside.
    pub left: bool,
}

impl PopupWindow {
    /// A button went down somewhere else: stay until it is released, in case it drags files here.
    pub fn hold_for_drag(&mut self) {
        self.dropping = Some(DropState { left: true, ..DropState::default() });
        self.timer(LEAVE_TIMER, Some(self.shared.cfg.app.popup_view.drop.leave_poll_ms));
    }

    pub fn drag_enter(&mut self, files: Vec<PathBuf>) {
        // Not files: nothing changes
        if files.is_empty() {
            return;
        }
        self.timer(LEAVE_TIMER, None);
        let again = self.dropping.as_ref().is_some_and(|d| d.files == files);
        match self.dropping.as_mut().filter(|_| again) {
            Some(d) => d.left = false,
            None => {
                self.dropping = Some(DropState { files, ..DropState::default() });
                post(Action::DragFiles { token: self.token });
            }
        }
        self.invalidate();
    }

    pub fn set_drop_states(&mut self, states: Vec<(String, Support)>) {
        if let Some(d) = self.dropping.as_mut() {
            d.states = states;
            self.invalidate();
        }
    }

    pub fn drop_support(&self, index: usize) -> Support {
        let path = self.slots.get(index).map(|s| s.item.path.as_str());
        let found = self.dropping.as_ref().and_then(|d| d.states.iter().find(|(p, _)| Some(p.as_str()) == path));
        found.map_or(Support::Unknown, |s| s.1)
    }

    pub(crate) fn drop_states(&self) -> Vec<Support> {
        (0..self.slots.len()).map(|i| self.drop_support(i)).collect()
    }

    /// What to draw while the drag is over the popup.
    pub(crate) fn drop_view<'a>(&self, states: &'a [Support]) -> Option<DropView<'a>> {
        let theme = &self.shared.cfg.theme;
        let accent = if self.theme.dark { theme.forms_dark.accent } else { theme.forms_light.accent };
        self.dropping.as_ref().filter(|d| !d.left).map(|d| DropView { states, over: d.over, accent })
    }

    /// The item at client point `pt` that would take the files.
    fn takes(&self, pt: (i32, i32)) -> Option<usize> {
        self.dropping.as_ref().filter(|d| !d.left && !d.files.is_empty())?;
        match self.hit(pt) {
            Some(Hit::Cell(i)) if self.drop_support(i) != Support::Cannot && self.slots.get(i).is_some_and(|s| s.item.subgroup.is_none()) => Some(i),
            _ => None,
        }
    }

    fn client(&self, (x, y): (i32, i32)) -> (i32, i32) {
        let mut pt = POINT { x, y };
        // SAFETY: Our own window and a stack point.
        unsafe {
            let _ = ScreenToClient(self.hwnd, &mut pt);
        }
        (pt.x, pt.y)
    }

    /// Pointer moved (screen px); true when a drop here would be taken.
    pub fn drag_over(&mut self, screen: (i32, i32)) -> bool {
        let over = self.takes(self.client(screen));
        if let Some(d) = self.dropping.as_mut() {
            if d.over != over {
                d.over = over;
                self.invalidate();
            }
        }
        over.is_some()
    }

    pub fn drag_leave(&mut self) {
        let poll = self.shared.cfg.app.popup_view.drop.leave_poll_ms;
        if let Some(d) = self.dropping.as_mut() {
            (d.over, d.left) = (None, true);
            self.timer(LEAVE_TIMER, Some(poll));
            self.invalidate();
        }
    }

    /// The files were dropped (screen px); true when an item takes them.
    pub fn drag_drop(&mut self, screen: (i32, i32)) -> bool {
        let over = self.takes(self.client(screen));
        let Some(d) = self.dropping.take() else { return false };
        if let Some(index) = over {
            post(Action::DropFiles { token: self.token, index, files: d.files });
        } else {
            post(Action::Close);
        }
        self.invalidate();
        over.is_some()
    }

    /// The drag left (or never arrived): once the button is up it is over, and so is the popup.
    pub(crate) fn on_leave_timer(&mut self) {
        // SAFETY: Plain button state queries.
        let held = unsafe { GetAsyncKeyState(i32::from(VK_LBUTTON.0)) < 0 || GetAsyncKeyState(i32::from(VK_RBUTTON.0)) < 0 };
        if held {
            return;
        }
        self.end_left_drag();
    }

    pub(crate) fn end_left_drag(&mut self) {
        // SAFETY: Our own timer.
        unsafe {
            let _ = KillTimer(self.hwnd, LEAVE_TIMER);
        }
        if self.dropping.take().is_some_and(|d| d.left) {
            post(Action::Close);
        }
        self.invalidate();
    }
}
