//! The popup host: owns the open popup chain and turns requests and window actions into work.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::Instant;

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Direct2D::{D2D1CreateFactory, D2D1_FACTORY_TYPE_SINGLE_THREADED};
use windows::Win32::Graphics::DirectWrite::{DWriteCreateFactory, DWRITE_FACTORY_TYPE_SHARED};

use super::actions::{self, WM_POPUP_ACTION, WM_POPUP_ANIM_DONE, WM_POPUP_ICON};
use super::drop::lookup::{Answer, WM_POPUP_DROP};
use super::guard::{DismissWatch, OpenGuard};
use super::loader::Loader;
use super::running_marks::{self, Found, Item, WM_POPUP_RUNNING};
use super::window;
use super::window_state::{PopupWindow, Shared, Slot};
use crate::config::ConfigBundle;
use crate::icons::IconService;
use crate::model::Settings;
use crate::paths::DataPaths;
use crate::process::{ClickPoint, PopupHost};
use crate::shell::com::ComGuard;

/// Something the resident must do on the popup's behalf.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PopupOutcome {
    Edit(String),
}

/// Final position and the off-taskbar origin a sliding popup moves between (px).
pub type Slide = ((i32, i32), (i32, i32));

/// One open (or sliding-out) popup window.
pub struct Open {
    pub cell: Rc<RefCell<PopupWindow>>,
    pub hwnd: HWND,
    pub token: u64,
    pub group_name: String,
    pub group_id: String,
    /// Final and off-taskbar origin positions when the window slides.
    pub slide: Option<Slide>,
}

pub struct PopupManager {
    pub(super) shared: Rc<Shared>,
    pub(super) paths: DataPaths,
    pub(super) controller: HWND,
    pub(super) chain: Vec<Open>,
    pub(super) closing: Vec<Open>,
    pub(super) guard: OpenGuard,
    pub(super) dismiss: DismissWatch,
    /// Waiting for the open popup to close; no point = centred (shortcut key).
    pub(super) pending: Option<(String, Option<ClickPoint>)>,
    pub(super) loader: Loader,
    /// Answers of the "can open" lookups (Q46).
    pub(super) openers: (Sender<Answer>, Receiver<Answer>),
    /// Answers of the running-window lookups.
    pub(super) running: (Sender<Found>, Receiver<Found>),
    pub(super) icons: Option<Arc<IconService>>,
    pub(super) titles: HashMap<String, String>,
    pub(super) subgroups: HashMap<String, Option<String>>,
    pub(super) settings: Settings,
    pub(super) last_sub_open: Instant,
    pub(super) next_token: u64,
    pub(super) probe_ms: Option<u32>,
    pub(super) request_at: Option<Instant>,
    /// Hover preview window, created on the first preview request.
    pub(super) preview: Option<super::preview::Preview>,
    /// The open root popup is a taskbar peek (shown without activation).
    pub(super) peek: bool,
    _com: ComGuard,
}

impl PopupManager {
    pub fn new(cfg: ConfigBundle, paths: DataPaths, settings: Settings) -> windows::core::Result<Self> {
        // SAFETY: Plain factory creation on the UI thread.
        let (d2d, dwrite) = unsafe { (D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?, DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?) };
        let probe_ms = std::env::var(&cfg.app.popup_view.probe_env).ok().and_then(|v| v.parse().ok());
        let loader = Loader::new(cfg.app.popup_view.icon_memory_cache_max);
        Ok(Self {
            shared: Rc::new(Shared { cfg, d2d, dwrite }), running: channel(), openers: channel(), paths, controller: HWND::default(), chain: Vec::new(), closing: Vec::new(),
            guard: OpenGuard::default(), dismiss: DismissWatch::default(), pending: None, loader, icons: None, titles: HashMap::new(), subgroups: HashMap::new(),
            settings, last_sub_open: Instant::now(), next_token: 1, probe_ms, request_at: None, preview: None, peek: false, _com: ComGuard::new(),
        })
    }

    /// The resident window that receives the popup's wake-up messages.
    pub fn set_controller(&mut self, hwnd: HWND) {
        self.controller = hwnd;
        actions::set_controller(hwnd);
    }

    /// Handles popup messages sent to the controller; `None` when `msg` is not one of them.
    pub fn handle_message(&mut self, msg: u32, wparam: WPARAM, lparam: LPARAM) -> Option<Option<PopupOutcome>> {
        match msg {
            WM_POPUP_ACTION => Some(self.drain_actions()),
            WM_POPUP_ICON => {
                self.drain_icons();
                Some(None)
            }
            WM_POPUP_DROP => {
                self.drain_openers();
                Some(None)
            }
            WM_POPUP_RUNNING => {
                self.drain_running();
                Some(None)
            }
            WM_POPUP_ANIM_DONE => {
                self.anim_done(wparam.0 as u64, lparam.0 != 0);
                Some(None)
            }
            _ => None,
        }
    }

    fn drain_actions(&mut self) -> Option<PopupOutcome> {
        let mut outcome = None;
        while let Some(action) = actions::next() {
            outcome = self.on_action(action).or(outcome);
        }
        outcome
    }

    fn drain_icons(&mut self) {
        let now = Instant::now();
        for r in self.loader.drain() {
            let Some(img) = r.image else { continue };
            crate::trace::mark("pop.icon");
            if let Some(open) = self.chain.iter().chain(self.closing.iter()).find(|o| o.token == r.token) {
                if let Ok(mut w) = open.cell.try_borrow_mut() {
                    if w.set_icon(&r.key, img, Some(now)) {
                        w.invalidate();
                    }
                }
            }
        }
    }

    fn drain_running(&mut self) {
        for found in self.running.1.try_iter() {
            if let Some(open) = self.chain.iter().find(|o| o.token == found.token) {
                if let Ok(mut w) = open.cell.try_borrow_mut() {
                    w.set_windows(&found.windows);
                }
            }
        }
    }

    /// Starts looking for the open windows of `open`'s items; drawing does not wait for it.
    pub(super) fn find_running(&self, open: &Open) {
        let Ok(w) = open.cell.try_borrow() else { return };
        let item = |s: &Slot| Item { path: s.item.path.clone(), args: s.item.args.clone(), subgroup: s.item.subgroup.is_some() };
        let app = &self.shared.cfg.app;
        let (items, cfg) = (w.slots.iter().map(item).collect(), app.popup_view.running.clone());
        running_marks::spawn(items, open.token, app.picker.clone(), cfg, self.controller.0 as isize, self.running.0.clone());
    }

    pub(super) fn icon_service(&mut self) -> Option<Arc<IconService>> {
        if self.icons.is_none() {
            self.icons = IconService::new(self.shared.cfg.app.icons.clone(), self.paths.clone()).ok().map(Arc::new);
        }
        self.icons.clone()
    }

    pub(super) fn in_chain(&self, hwnd: isize) -> bool {
        self.chain.iter().any(|o| o.hwnd.0 as isize == hwnd)
    }

    pub(super) fn destroy(open: Open) {
        if let Ok(w) = open.cell.try_borrow() {
            w.cancel.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        super::drop::target::revoke(open.hwnd);
        window::destroy(open.hwnd);
        drop(open);
    }
}

impl PopupHost for PopupManager {
    fn show_popup(&mut self, group: &str, at: ClickPoint) {
        if self.promote_peek(group) {
            return;
        }
        self.request_at = Some(Instant::now());
        self.request(group, Some(at));
    }

    fn show_popup_centered(&mut self, group: &str) {
        if self.promote_peek(group) {
            return;
        }
        self.request_at = Some(Instant::now());
        self.request(group, None);
    }
}
