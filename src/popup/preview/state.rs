//! Preview window state: async lookup, thumbnail registration, size and placement, hiding.

use std::rc::Rc;
use std::sync::mpsc::{channel, Receiver, Sender};

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    KillTimer, SetTimer, SetWindowPos, ShowWindow, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW,
    SW_HIDE,
};

use super::layout::{self, ThumbLayout};
use super::lookup::{self, Lookup};
use super::matching::Found;
use super::render::{measure, Formats};
use super::surface::Surface;
use super::thumbs::Thumb;
use super::Request;
use crate::popup::window::{round_corners, set_dark};
use crate::popup::window_state::Shared;

pub const HIDE_TIMER: usize = 1;

pub enum Content {
    Thumbs { layout: ThumbLayout, thumbs: Vec<Thumb> },
    Tooltip { size: (f32, f32), name_height: f32 },
}

pub struct PreviewWindow {
    pub hwnd: HWND,
    pub shared: Rc<Shared>,
    generation: u64,
    pending: Option<Request>,
    pub shown: Option<Request>,
    pub content: Option<Content>,
    pub hover: Option<usize>,
    pub pointer_inside: bool,
    pub tracking_leave: bool,
    pub surface: Option<Surface>,
    tx: Sender<Lookup>,
    rx: Receiver<Lookup>,
}

impl PreviewWindow {
    pub fn new(hwnd: HWND, shared: Rc<Shared>) -> Self {
        let (tx, rx) = channel();
        Self {
            hwnd, shared, generation: 0, pending: None, shown: None, content: None, hover: None,
            pointer_inside: false, tracking_leave: false, surface: None, tx, rx,
        }
    }

    fn same_item(a: Option<&Request>, b: &Request) -> bool {
        a.is_some_and(|a| a.token == b.token && a.index == b.index && a.path == b.path)
    }

    /// Looks up the item's windows off the UI thread; the current content stays until the result arrives.
    pub fn show(&mut self, req: Request) {
        self.keep();
        if Self::same_item(self.shown.as_ref(), &req) || Self::same_item(self.pending.as_ref(), &req) {
            return;
        }
        self.generation += 1;
        let cfg = &self.shared.cfg.app;
        let (picker, max) = (cfg.picker.clone(), cfg.popup_view.preview.max_windows);
        lookup::spawn(req.path.clone(), self.generation, picker, max, self.hwnd.0 as isize, self.tx.clone());
        self.pending = Some(req);
    }

    pub fn keep(&mut self) {
        // SAFETY: Our own timer.
        unsafe {
            let _ = KillTimer(self.hwnd, HIDE_TIMER);
        }
    }

    pub fn schedule_hide(&mut self) {
        if self.pointer_inside || (self.shown.is_none() && self.pending.is_none()) {
            return;
        }
        // SAFETY: Timer on our own window.
        unsafe { SetTimer(self.hwnd, HIDE_TIMER, self.shared.cfg.app.popup_view.preview.hide_grace_ms, None) };
    }

    /// Hides the window and unregisters every thumbnail; an in-flight lookup is ignored.
    pub fn hide(&mut self) {
        self.keep();
        self.generation += 1;
        (self.pending, self.shown, self.content, self.hover, self.surface) = (None, None, None, None, None);
        // SAFETY: Our own window.
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_HIDE);
        }
    }

    /// A lookup finished; only the newest one is shown.
    pub fn on_ready(&mut self) {
        let newest = self.rx.try_iter().filter(|l| l.generation == self.generation).last();
        let (Some(found), Some(req)) = (newest, self.pending.take()) else { return };
        self.present(req, found.windows);
    }

    fn present(&mut self, req: Request, found: Vec<Found>) {
        crate::trace::mark("preview.present");
        let shared = self.shared.clone();
        let Ok(formats) = Formats::new(&shared.dwrite, &shared.cfg.theme, &shared.cfg.app.popup_view.preview) else { return };
        let thumbs: Vec<Thumb> = found.into_iter().filter_map(|f| Thumb::register(self.hwnd, f.hwnd, f.title)).collect();
        let content = if thumbs.is_empty() { self.tooltip(&req, &formats) } else { self.thumbs(thumbs) };
        let size = match &content {
            Content::Thumbs { layout, .. } => (layout.width, layout.height),
            Content::Tooltip { size, .. } => *size,
        };
        let px = ((size.0 * req.scale).ceil() as i32, (size.1 * req.scale).ceil() as i32);
        let offset = (shared.cfg.app.popup_view.preview.offset * req.scale).round() as i32;
        let (x, y) = layout::place(px, req.cell, req.popup, req.work, offset);
        set_dark(self.hwnd, req.theme.dark);
        round_corners(self.hwnd);
        // SAFETY: Our own window; sized and shown without activation.
        unsafe {
            let _ = SetWindowPos(self.hwnd, HWND_TOPMOST, x, y, px.0, px.1, SWP_NOACTIVATE);
        }
        if let Content::Thumbs { layout, thumbs } = &content {
            thumbs.iter().zip(&layout.boxes).for_each(|(t, b)| t.show_at(b.thumb, req.scale));
        }
        self.surface = Surface::new(&shared, self.hwnd, req.scale, formats).ok();
        (self.content, self.shown, self.hover) = (Some(content), Some(req), None);
        self.render();
        // SAFETY: Our own window, shown without activation.
        unsafe {
            let _ = SetWindowPos(self.hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_NOMOVE | SWP_NOSIZE);
        }
    }

    fn thumbs(&self, thumbs: Vec<Thumb>) -> Content {
        let sources: Vec<(f32, f32)> = thumbs.iter().map(Thumb::source_size).collect();
        Content::Thumbs { layout: layout::thumbs(&sources, &self.shared.cfg.app.popup_view.preview), thumbs }
    }

    fn tooltip(&self, req: &Request, formats: &Formats) -> Content {
        let dw = &self.shared.dwrite;
        let (name, path) = (measure(dw, &formats.name, &req.name), measure(dw, &formats.path, &req.path));
        Content::Tooltip { size: layout::tooltip(name, path, &self.shared.cfg.app.popup_view.preview), name_height: name.1 }
    }
}
