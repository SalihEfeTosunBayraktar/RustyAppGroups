//! Messages of the preview window: paint, lookup results, hide timer, hover and click on a thumbnail.

use windows::Win32::Foundation::{LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::ValidateRect;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::Input::KeyboardAndMouse::{TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT};
use windows::Win32::UI::WindowsAndMessaging::{
    GetCursorPos, MA_NOACTIVATE, WM_ERASEBKGND, WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEMOVE, WM_PAINT, WM_TIMER,
};

use super::lookup::WM_PREVIEW_READY;
use super::render::{Body, Scene};
use super::state::{Content, PreviewWindow, HIDE_TIMER};
use super::thumbs::bring_to_front;
use crate::popup::actions::{post, Action};

fn xy(lparam: LPARAM) -> (i32, i32) {
    (i32::from(lparam.0 as u16 as i16), i32::from((lparam.0 >> 16) as u16 as i16))
}

impl PreviewWindow {
    pub fn handle(&mut self, msg: u32, wparam: WPARAM, lparam: LPARAM) -> Option<LRESULT> {
        match msg {
            WM_PAINT => {
                self.render();
                // SAFETY: Our own window; validating ends the WM_PAINT cycle.
                unsafe {
                    let _ = ValidateRect(self.hwnd, None);
                }
            }
            WM_ERASEBKGND => return Some(LRESULT(1)),
            WM_MOUSEACTIVATE => return Some(LRESULT(MA_NOACTIVATE as isize)),
            WM_PREVIEW_READY => self.on_ready(),
            WM_TIMER if wparam.0 == HIDE_TIMER => self.on_hide_timer(),
            WM_MOUSEMOVE => self.on_move(xy(lparam)),
            WM_MOUSELEAVE => {
                (self.pointer_inside, self.tracking_leave) = (false, false);
                self.set_hover(None);
                self.schedule_hide();
            }
            WM_LBUTTONUP => self.on_click(xy(lparam)),
            _ => return None,
        }
        Some(LRESULT(0))
    }

    /// Hides unless the pointer is back on the previewed item (a hover message may have raced the leave).
    fn on_hide_timer(&mut self) {
        let mut pt = POINT::default();
        // SAFETY: Stack point.
        let ok = unsafe { GetCursorPos(&mut pt) }.is_ok();
        let on_item = self.shown.as_ref().is_some_and(|r| ok && pt.x >= r.cell.left && pt.x < r.cell.right && pt.y >= r.cell.top && pt.y < r.cell.bottom);
        if on_item || self.pointer_inside {
            self.keep();
        } else {
            self.hide();
        }
    }

    fn hit(&self, (x, y): (i32, i32)) -> Option<usize> {
        let scale = self.shown.as_ref()?.scale;
        let Some(Content::Thumbs { layout, .. }) = &self.content else { return None };
        let (x, y) = (x as f32 / scale, y as f32 / scale);
        layout.boxes.iter().position(|b| b.frame.contains(x, y))
    }

    fn on_move(&mut self, pt: (i32, i32)) {
        self.pointer_inside = true;
        self.keep();
        if !self.tracking_leave {
            let mut tme = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: self.hwnd, dwHoverTime: 0 };
            // SAFETY: Sized struct for our own window.
            self.tracking_leave = unsafe { TrackMouseEvent(&mut tme) }.is_ok();
        }
        self.set_hover(self.hit(pt));
    }

    fn set_hover(&mut self, hover: Option<usize>) {
        if hover != self.hover {
            self.hover = hover;
            self.render();
        }
    }

    /// Brings the clicked window to front (restored if minimized) and closes the popup.
    fn on_click(&mut self, pt: (i32, i32)) {
        let Some(i) = self.hit(pt) else { return };
        let Some(Content::Thumbs { thumbs, .. }) = &self.content else { return };
        let Some(source) = thumbs.get(i).map(|t| t.source) else { return };
        bring_to_front(source);
        self.hide();
        post(Action::Close);
    }

    pub fn render(&self) {
        let (Some(surface), Some(content), Some(req)) = (&self.surface, &self.content, &self.shown) else { return };
        let cfg = &self.shared.cfg;
        let (palette, popup) = if req.theme.dark { (&cfg.theme.dark, &cfg.theme.popup_dark) } else { (&cfg.theme.light, &cfg.theme.popup_light) };
        let titles: Vec<String>;
        let body = match content {
            Content::Thumbs { layout, thumbs } => {
                titles = thumbs.iter().map(|t| t.title.clone()).collect();
                Body::Thumbs { layout, titles: &titles, hover: self.hover }
            }
            Content::Tooltip { size, name_height } => Body::Tooltip { name: &req.name, path: &req.path, size: *size, name_height: *name_height },
        };
        let preview = &cfg.app.popup_view.preview;
        // The preview is never active, so it paints the popup's opaque surface instead of a DWM backdrop
        let scene = Scene { body, palette, popup, accent_tint: req.theme.accent_tint, backdrop: false, cfg: preview, label_opacity: cfg.app.popup_view.label_opacity };
        surface.draw(&scene);
    }
}
