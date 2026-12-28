//! What a press on an item asks for: open or switch, a new instance, the context menu.

use windows::Win32::Foundation::{LRESULT, POINT};
use windows::Win32::Graphics::Gdi::ClientToScreen;

use super::actions::{post, Action};
use super::draw::Hit;
use super::window_state::{Handled, PopupWindow};

impl PopupWindow {
    /// A click or Enter on item `index`; `fresh` asks for a new instance.
    pub(super) fn activate(&self, index: usize, fresh: bool) {
        let token = self.token;
        post(if fresh { Action::ItemNew { token, index } } else { Action::ItemClick { token, index } });
    }

    pub(super) fn on_middle(&mut self, pt: (i32, i32)) {
        if let (Some(Hit::Cell(i)), Some(Hit::Cell(j))) = (self.pressed.take(), self.hit(pt)) {
            if i == j {
                self.activate(i, true);
            }
        }
    }

    pub(super) fn on_right(&mut self, pt: (i32, i32)) -> Handled {
        let Some(Hit::Cell(index)) = self.hit(pt) else { return Handled::Result(LRESULT(0)) };
        let mut screen = POINT { x: pt.0, y: pt.1 };
        // SAFETY: Our own window and a stack point.
        unsafe {
            let _ = ClientToScreen(self.hwnd, &mut screen);
        }
        Handled::Menu { index, x: screen.x, y: screen.y }
    }
}
