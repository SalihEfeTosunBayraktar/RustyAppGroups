//! Manager side of the hover preview (Q21): turns hover actions into preview requests.

use windows::Win32::Foundation::RECT;
use windows::Win32::UI::WindowsAndMessaging::GetWindowRect;

use super::manager::PopupManager;
use super::monitor::geo_at;
use super::placement::IRect;
use super::preview::{Preview, Request};

impl PopupManager {
    pub(super) fn on_hover(&mut self, index: Option<usize>) {
        let Some(preview) = self.preview.as_ref() else { return };
        match index {
            Some(_) => preview.keep(),
            None if self.menu_open() => preview.hide(),
            None => preview.schedule_hide(),
        }
    }

    pub(super) fn on_hover_due(&mut self, token: u64, index: usize) {
        let enabled = self.settings.enable_item_hover_preview;
        let req = self.preview_request(token, index).filter(|_| enabled && !self.menu_open());
        let Some(req) = req else { return self.hide_preview() };
        if self.preview.is_none() {
            match Preview::new(self.shared.clone()) {
                Ok(p) => self.preview = Some(p),
                Err(e) => return crate::diagnostics::note(&format!("preview init: {e}")),
            }
        }
        if let Some(p) = self.preview.as_ref() {
            p.show(req);
        }
    }

    pub(super) fn hide_preview(&self) {
        if let Some(p) = self.preview.as_ref() {
            p.hide();
        }
    }

    /// The hovered item and its screen geometry; `None` for sub-group items and closed popups.
    fn preview_request(&self, token: u64, index: usize) -> Option<Request> {
        let open = self.chain.iter().find(|o| o.token == token)?;
        let w = open.cell.try_borrow().ok()?;
        let slot = w.slots.get(index).filter(|s| s.item.subgroup.is_none())?;
        let button = w.layout.cells.get(index)?.button;
        let mut rc = RECT::default();
        // SAFETY: Our own popup window.
        unsafe { GetWindowRect(open.hwnd, &mut rc).ok()? };
        let px = |v: f32| (v * w.scale).round() as i32;
        let down = w.field_view(std::time::Instant::now()).shift;
        let cell = IRect {
            left: rc.left + px(button.left),
            top: rc.top + px(button.top - w.scroll + down),
            right: rc.left + px(button.right),
            bottom: rc.top + px(button.bottom - w.scroll + down),
        };
        let work = geo_at((cell.left + cell.right) / 2, (cell.top + cell.bottom) / 2).work;
        let popup = IRect { left: rc.left, top: rc.top, right: rc.right, bottom: rc.bottom };
        Some(Request {
            token, index, path: slot.item.path.clone(), name: slot.item.title.clone(),
            cell, popup, work, scale: w.scale, theme: w.theme,
        })
    }
}
