//! A popup on a hidden, never shown window: real state, real messages, pictures off screen.

use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Instant;

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Direct2D::{D2D1CreateFactory, D2D1_FACTORY_TYPE_SINGLE_THREADED};
use windows::Win32::Graphics::DirectWrite::{DWriteCreateFactory, DWRITE_FACTORY_TYPE_SHARED};
use windows::Win32::UI::WindowsAndMessaging::SendMessageW;

use super::draw_cache::DrawCache;
use super::items::PopupItem;
use super::layout::layout;
use super::metrics::window_size_px;
use super::spec::PopupSpec;
use super::window::{self, CreateParams};
use super::window_state::{PopupWindow, Shared, Slot};
use crate::config::ConfigBundle;
use crate::forms::shot_util::out_dir;
use crate::icons::{Bgra, IconService, Wic};
use crate::paths::DataPaths;
use crate::shell::com::ComGuard;
use crate::ui_common::offscreen;

/// English demo items: title and the system program whose icon it borrows.
pub const DEMO: [(&str, &str); 7] = [
    ("Notepad", r"C:\Windows\System32\notepad.exe"),
    ("Explorer", r"C:\Windows\explorer.exe"),
    ("Terminal", r"C:\Windows\System32\cmd.exe"),
    ("Registry", r"C:\Windows\regedit.exe"),
    ("Tasks", r"C:\Windows\System32\Taskmgr.exe"),
    ("Control", r"C:\Windows\System32\control.exe"),
    ("Char Map", r"C:\Windows\System32\charmap.exe"),
];

static CLASSES: AtomicU32 = AtomicU32::new(0);

pub struct TestPopup {
    pub cell: Rc<RefCell<PopupWindow>>,
    pub hwnd: HWND,
    _com: ComGuard,
}

impl TestPopup {
    pub fn new(spec: PopupSpec, items: &[(&str, &str)]) -> Self {
        let com = ComGuard::new();
        let cfg = ConfigBundle::load_embedded().unwrap();
        // SAFETY: Plain factory creation on this thread.
        let (d2d, dwrite) = unsafe {
            (D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None).unwrap(), DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED).unwrap())
        };
        let spec = PopupSpec { items: items.len(), ..spec };
        let (app, size) = (&cfg.app, window_size_px(&spec, &cfg.app.popup, 1.0, 4000));
        let lay = layout(&spec, &app.popup, &app.popup_view, size.0 as f32, size.1 as f32);
        let root = std::env::temp_dir().join(format!("appgroup-rs-testpopup-{}-{}", std::process::id(), CLASSES.fetch_add(1, Ordering::Relaxed)));
        let service = IconService::new(app.icons.clone(), DataPaths::new(&root, app.paths.clone())).unwrap();
        let slots = items
            .iter()
            .map(|(title, path)| {
                let item = PopupItem { path: (*path).into(), args: String::new(), title: (*title).into(), custom_icon: None, subgroup: None };
                let image = service.icon_scaled(Path::new(path), None, app.popup.icon_size).ok().map(std::sync::Arc::new);
                Slot { item, key: ((*path).into(), None, app.popup.icon_size), image, arrived: None, window: None }
            })
            .collect();
        drop(service);
        let _ = std::fs::remove_dir_all(root);
        let class = format!("AppGroupRsPopupTest{}-{}", std::process::id(), CLASSES.fetch_add(1, Ordering::Relaxed));
        let hwnd = window::create(&CreateParams { class: &class, pos: (0, 0), size, topmost: false, probe: false }).unwrap();
        let shared = Rc::new(Shared { cfg, d2d, dwrite });
        let mut state = PopupWindow::new(hwnd, 1, spec, lay, slots, shared);
        state.menu.no_match = "No match".into();
        let cell = Rc::new(RefCell::new(state));
        window::attach(hwnd, &cell);
        Self { cell, hwnd, _com: com }
    }

    pub fn send(&self, msg: u32, wparam: usize, lparam: isize) {
        // SAFETY: Our own window on this thread.
        unsafe { SendMessageW(self.hwnd, msg, WPARAM(wparam), LPARAM(lparam)) };
    }

    /// The popup as it would be painted now.
    pub fn picture_at(&self, dark: bool, scale: f32, now: Instant) -> Bgra {
        let mut w = self.cell.borrow_mut();
        w.theme.dark = dark;
        let shown = std::mem::replace(&mut w.scale, scale);
        let shared = w.shared.clone();
        let (width, height) = ((w.layout.width * scale).round() as u32, ((w.layout.height + w.field_view(now).extra) * scale).round() as u32);
        let image = offscreen::render(width, height, 96.0 * scale, |rt| {
            let mut cache = DrawCache::new(rt, &shared.dwrite, &shared.cfg.theme, &shared.cfg.app.popup_view, &w.spec).unwrap();
            for (i, slot) in w.slots.iter().enumerate() {
                if let Some(image) = &slot.image {
                    cache.set_icon(rt, i, image);
                }
            }
            w.paint_into(rt, &cache, now);
        })
        .unwrap();
        // Hit testing goes on at the window's own scale
        w.scale = shown;
        image
    }

    pub fn save(&self, name: &str, dark: bool) {
        // Past the morph, so the field is at rest
        self.save_at(name, dark, Instant::now() + std::time::Duration::from_secs(1));
    }

    pub fn save_at(&self, name: &str, dark: bool, now: Instant) {
        let image = self.picture_at(dark, 2.0, now);
        assert!(!image.is_blank(), "{name}");
        std::fs::write(out_dir().join(format!("{name}.png")), Wic::new().unwrap().encode_png(&image).unwrap()).unwrap();
    }
}

impl Drop for TestPopup {
    fn drop(&mut self) {
        window::destroy(self.hwnd);
    }
}
