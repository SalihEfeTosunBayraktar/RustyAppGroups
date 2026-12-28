//! Hover preview (Q21): live DWM thumbnails of an item's open windows, or a name/path tooltip.
//! Nothing is created until an item has been hovered for `hover_delay_ms`.

mod input;
pub mod layout;
mod lookup;
pub mod matching;
pub mod render;
mod state;
mod surface;
pub mod target;
mod thumbs;
mod window;

#[cfg(test)]
mod layout_tests;
#[cfg(test)]
mod matching_tests;
#[cfg(test)]
mod render_tests;
#[cfg(test)]
mod thumbs_tests;

use std::cell::RefCell;
use std::rc::Rc;

use super::placement::IRect;
use super::window_state::Shared;
use crate::ui_common::theme::ResolvedTheme;
use state::PreviewWindow;
pub use thumbs::bring_to_front;

/// What to preview: one popup item and where it sits on screen (px).
#[derive(Debug, Clone)]
pub struct Request {
    pub token: u64,
    pub index: usize,
    pub path: String,
    pub name: String,
    pub cell: IRect,
    pub popup: IRect,
    pub work: IRect,
    pub scale: f32,
    pub theme: ResolvedTheme,
}

/// The preview window, owned by the popup manager; destroyed on drop.
pub struct Preview {
    cell: Rc<RefCell<PreviewWindow>>,
}

impl Preview {
    pub fn new(shared: Rc<Shared>) -> windows::core::Result<Self> {
        let hwnd = window::create(&shared.cfg.app.popup_view.preview.window_class)?;
        let cell = Rc::new(RefCell::new(PreviewWindow::new(hwnd, shared)));
        window::attach(hwnd, &cell);
        Ok(Self { cell })
    }

    fn with(&self, f: impl FnOnce(&mut PreviewWindow)) {
        if let Ok(mut w) = self.cell.try_borrow_mut() {
            f(&mut w);
        }
    }

    pub fn show(&self, req: Request) {
        self.with(|w| w.show(req));
    }

    /// The pointer is on a popup item again: cancel a pending hide.
    pub fn keep(&self) {
        self.with(PreviewWindow::keep);
    }

    /// The pointer left the popup items: hide after the grace time unless it is over the preview.
    pub fn schedule_hide(&self) {
        self.with(PreviewWindow::schedule_hide);
    }

    pub fn hide(&self) {
        self.with(PreviewWindow::hide);
    }
}

impl Drop for Preview {
    fn drop(&mut self) {
        let hwnd = self.cell.borrow().hwnd;
        self.hide();
        window::destroy(hwnd);
    }
}
