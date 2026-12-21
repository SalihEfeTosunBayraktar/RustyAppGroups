//! Resident side of the taskbar peek: a cursor poll timer that only does real work over a taskbar.

use std::collections::HashMap;
use std::time::Instant;

use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::UI::WindowsAndMessaging::{GetCursorPos, KillTimer, SetTimer};

use super::logic::{Command, PeekLogic, Seen};
use super::taskbar::{contains, under_cursor, Button, Under};
use super::worker::ProbeWorker;
use crate::config::{PeekConfig, PopupView};
use crate::model::GroupStore;
use crate::shell::lnk_write::group_app_id;

/// Timer id on the resident window.
pub const PEEK_TIMER: usize = 0x5045;

/// What the tracker needs from the popup host.
pub trait PeekTarget {
    /// `(peek_open, normal_open)`.
    fn peek_status(&self) -> (bool, bool);
    fn peek(&mut self, group: &str, at: (i32, i32));
    fn hide_peek(&mut self);
}

pub struct PeekTracker {
    cfg: PeekConfig,
    popup_classes: [String; 2],
    logic: PeekLogic,
    /// UI Automation thread, started the first time the cursor is over a taskbar.
    probe: Option<ProbeWorker>,
    cached: Option<Button>,
    /// Cursor point of the last lookup asked for (none again while the cursor rests off any button).
    probed_at: Option<(i32, i32)>,
    /// Group AUMID (`AppGroupRs.Group.<hash>`) to group name.
    groups: HashMap<String, String>,
    hwnd: HWND,
    interval: u32,
}

impl PeekTracker {
    pub fn new(view: &PopupView) -> Self {
        let cfg = view.peek.clone();
        let logic = PeekLogic::new(cfg.hover_delay_ms, cfg.hide_grace_ms);
        let popup_classes = [view.window_class.clone(), view.preview.window_class.clone()];
        Self { cfg, popup_classes, logic, probe: None, cached: None, probed_at: None, groups: HashMap::new(), hwnd: HWND::default(), interval: 0 }
    }

    pub fn set_groups(&mut self, store: &GroupStore) {
        self.groups = store.groups.values().map(|g| (group_app_id(&g.group_name), g.group_name.clone())).collect();
    }

    /// The window that owns the poll timer.
    pub fn attach(&mut self, hwnd: HWND) {
        self.hwnd = hwnd;
    }

    /// Starts (idle interval) or stops the poll timer; off also ends the UI Automation thread.
    pub fn set_enabled(&mut self, on: bool) {
        (self.cached, self.probed_at) = (None, None);
        if !on {
            // Dropping the sender ends the worker's receive loop, so nothing idles while off
            self.probe = None;
        }
        self.logic = PeekLogic::new(self.cfg.hover_delay_ms, self.cfg.hide_grace_ms);
        self.arm(if on { self.cfg.idle_poll_ms } else { 0 });
    }

    pub fn enabled(&self) -> bool {
        self.interval != 0
    }

    fn arm(&mut self, ms: u32) {
        if ms == self.interval {
            return;
        }
        // SAFETY: Timer on the resident's own window.
        unsafe {
            if ms == 0 {
                let _ = KillTimer(self.hwnd, PEEK_TIMER);
            } else {
                SetTimer(self.hwnd, PEEK_TIMER, ms, None);
            }
        }
        self.interval = ms;
    }

    /// One poll: classify the window under the cursor, look up the button only over a taskbar.
    pub fn tick(&mut self, target: &mut impl PeekTarget) {
        if !self.enabled() {
            return;
        }
        let mut pt = POINT::default();
        // SAFETY: Plain cursor query.
        if unsafe { GetCursorPos(&mut pt) }.is_err() {
            return;
        }
        self.tick_at((pt.x, pt.y), target);
    }

    /// One poll with the cursor at `at` (tests pass a synthetic point; the real cursor is never moved).
    pub fn tick_at(&mut self, at: (i32, i32), target: &mut impl PeekTarget) {
        let classes = [self.popup_classes[0].as_str(), self.popup_classes[1].as_str()];
        let under = under_cursor(at, &self.cfg.taskbar_classes, &classes);
        let group = if under == Under::Taskbar { self.group_at(at) } else { None };
        let (peek_open, normal_open) = target.peek_status();
        let seen = Seen { group, in_popup: under == Under::Popup, peek_open, normal_open };
        match self.logic.step(&seen, Instant::now()) {
            Some(Command::Show(name)) => target.peek(&name, at),
            Some(Command::Hide) => target.hide_peek(),
            None => {}
        }
        let fast = under == Under::Taskbar || self.logic.busy();
        self.arm(if fast { self.cfg.active_poll_ms } else { self.cfg.idle_poll_ms });
    }

    /// The group of the pinned button under `at`. UI Automation runs on its own thread, once per
    /// button entered; its answer is used from the next poll on, so this never blocks.
    pub(super) fn group_at(&mut self, at: (i32, i32)) -> Option<String> {
        let worker = self.probe.get_or_insert_with(|| ProbeWorker::uia(self.cfg.clone()));
        if let Some((_, found)) = worker.latest() {
            self.cached = found;
        }
        let slop = self.cfg.edge_slop_px;
        let inside = self.cached.as_ref().is_some_and(|b| contains(&inflate(&b.rect, slop), at));
        if !inside && self.probed_at != Some(at) {
            self.probed_at = Some(at);
            worker.request(at);
        }
        self.cached.as_ref().filter(|_| inside).and_then(|b| self.groups.get(&b.aumid).cloned())
    }

    #[cfg(test)]
    pub(super) fn has_worker(&self) -> bool {
        self.probe.is_some()
    }

    #[cfg(test)]
    pub(super) fn with_worker(view: &PopupView, worker: ProbeWorker) -> Self {
        let mut t = Self::new(view);
        t.probe = Some(worker);
        t
    }
}

/// `rect` grown by `px` on every side: once on a button, a jittering cursor at its edge stays on it.
fn inflate(rect: &windows::Win32::Foundation::RECT, px: i32) -> windows::Win32::Foundation::RECT {
    windows::Win32::Foundation::RECT { left: rect.left - px, top: rect.top - px, right: rect.right + px, bottom: rect.bottom + px }
}
