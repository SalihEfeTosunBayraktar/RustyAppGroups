//! The manager's side of a file drop (Q46): look up who can open the files, and open them.

use std::path::PathBuf;

use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_RBUTTON};

use super::drop::{lookup, open, support::What};
use super::manager::PopupManager;
use crate::diagnostics::{item_kind, note};

impl PopupManager {
    /// A drag is over one of our popups (or left it and is not over yet): do not close them.
    pub(super) fn dragging(&self) -> bool {
        self.chain.iter().any(|o| o.cell.try_borrow().map_or(true, |w| w.dropping.is_some()))
    }

    /// Focus left the popups: close them, unless a mouse button is down and may be dragging files.
    pub(super) fn close_unless_dragging(&mut self) {
        // SAFETY: Plain button state queries.
        let held = unsafe { GetAsyncKeyState(i32::from(VK_LBUTTON.0)) < 0 || GetAsyncKeyState(i32::from(VK_RBUTTON.0)) < 0 };
        let root = self.chain.first().filter(|_| held).and_then(|o| o.cell.try_borrow_mut().ok().map(|mut w| w.hold_for_drag()));
        if root.is_none() {
            self.close_chain();
        }
    }

    pub(super) fn find_openers(&self, token: u64) {
        let Some(found) = self.chain.iter().find(|o| o.token == token) else { return };
        let Ok(w) = found.cell.try_borrow() else { return };
        let Some(drag) = w.dropping.as_ref() else { return };
        let items = w.slots.iter().map(|s| (s.item.path.clone(), s.item.args.clone())).collect();
        let cfg = self.shared.cfg.app.popup_view.drop.clone();
        lookup::spawn(items, What::of(&drag.files), cfg, token, self.controller.0 as isize, self.openers.0.clone());
    }

    pub(super) fn drain_openers(&mut self) {
        for answer in self.openers.1.try_iter() {
            if let Some(found) = self.chain.iter().find(|o| o.token == answer.token) {
                if let Ok(mut w) = found.cell.try_borrow_mut() {
                    w.set_drop_states(answer.states);
                }
            }
        }
    }

    pub(super) fn drop_files(&mut self, token: u64, index: usize, files: Vec<PathBuf>) {
        let item = self.chain.iter().find(|o| o.token == token).and_then(|o| o.cell.try_borrow().ok()?.slots.get(index).map(|s| s.item.clone()));
        self.close_chain();
        let Some(item) = item else { return };
        let app = &self.shared.cfg.app;
        let (drop, launch) = (app.popup_view.drop.clone(), app.launch.clone());
        std::thread::spawn(move || {
            if let Err(e) = open::open_files(&item.path, &item.args, &files, &drop, &launch) {
                note(&format!("drop on an item ({}): {e}", item_kind(&item.path)));
            }
        });
    }
}
