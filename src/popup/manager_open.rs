//! Opening popups: request rules, building the window at its final size, first frame, show.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::POINT;
use windows::Win32::UI::WindowsAndMessaging::{GetCursorPos, GetForegroundWindow, SetTimer, ShowWindow, SW_SHOW, SW_SHOWNOACTIVATE};

use super::anim::{expo_out, slide_frames, steps, ContentAnim};
use super::animator::{refresh_interval_ms, spawn, AnimPlan};
use super::foreground::activate;
use super::guard::Decision;
use super::manager::{Open, PopupManager, Slide};
use super::placement::{content_slide, launched_from_taskbar, place, place_centered, place_sub, slide_origin, MonitorGeo};
use super::window_input::{FOCUS_TIMER, PROBE_TIMER};
use super::{monitor, window};
use crate::diagnostics::note;
use crate::model::{GroupStore, Settings};
use crate::process::ClickPoint;

/// How a popup is opened: click point, monitor, sub-popup or root, sliding or not.
pub(super) struct OpenHow {
    pub cursor: (i32, i32),
    pub geo: MonitorGeo,
    pub is_sub: bool,
    pub from_taskbar: bool,
    pub slide: bool,
    /// No click point: the middle of the monitor under the cursor.
    pub centered: bool,
}

fn cursor_pos() -> (i32, i32) {
    let mut pt = POINT::default();
    // SAFETY: Plain cursor query.
    unsafe {
        let _ = GetCursorPos(&mut pt);
    }
    (pt.x, pt.y)
}

impl PopupManager {
    pub(super) fn request(&mut self, group: &str, at: Option<ClickPoint>) {
        let ignore_ms = self.shared.cfg.app.animation.reopen_ignore_ms;
        match self.guard.decide(group, Instant::now(), ignore_ms) {
            Decision::Ignore => {}
            Decision::Open => self.open_root(group, at),
            Decision::AfterClose => {
                self.pending = Some((group.to_string(), at));
                if !self.chain.is_empty() {
                    self.close_chain();
                }
            }
        }
    }

    pub(super) fn open_root(&mut self, name: &str, at: Option<ClickPoint>) {
        if let Ok(settings) = Settings::load(&self.paths.settings_file()) {
            self.settings = settings;
        }
        crate::trace::mark("pop.open_root");
        let cursor = at.map_or_else(cursor_pos, |p| (p.x, p.y));
        let geo = monitor::geo_at(cursor.0, cursor.1);
        let centered = at.is_none();
        let from_taskbar = !centered && launched_from_taskbar(cursor, &geo, &self.shared.cfg.app.popup_view);
        let slide = from_taskbar && self.settings.enable_window_slide_animation;
        let how = OpenHow { cursor, geo, is_sub: false, from_taskbar, slide, centered };
        let Some(open) = self.open_group(name, &how) else { return };
        self.guard.opened(name);
        self.chain.push(open);
    }

    /// Opens subgroup `name` from chain entry `parent`, replacing deeper sub-popups.
    pub(super) fn open_sub(&mut self, parent: usize, name: &str) {
        self.chain.drain(parent + 1..).for_each(Self::destroy);
        let cursor = cursor_pos();
        let geo = monitor::geo_at(cursor.0, cursor.1);
        let how = OpenHow { cursor, geo, is_sub: true, from_taskbar: false, slide: false, centered: false };
        let Some(open) = self.open_group(name, &how) else { return };
        self.last_sub_open = Instant::now();
        let root = self.chain[0].hwnd;
        // SAFETY: Timer on our own root window; it dies with the window.
        unsafe { SetTimer(root, FOCUS_TIMER, self.shared.cfg.app.animation.focus_poll_ms, None) };
        self.chain.push(open);
    }

    fn open_group(&mut self, name: &str, how: &OpenHow) -> Option<Open> {
        let store = GroupStore::load(&self.paths.groups_file()).map_err(|e| note(&format!("popup: {e}"))).ok()?;
        crate::group_ops::heal::heal_in_background(self.paths.clone(), name.to_string());
        let Some((id, group)) = store.find_by_name(name).map(|(i, g)| (i.clone(), g.clone())) else {
            note("popup: no group has the requested name");
            return None;
        };
        let token = self.next_token;
        self.next_token += 1;
        let (cell, slide) = self.build(&group, how, token)?;
        let hwnd = cell.borrow().hwnd;
        crate::trace::mark("pop.built");
        let open = Open { cell, hwnd, token, group_name: group.group_name.clone(), group_id: id, slide };
        self.show(&open);
        self.find_running(&open);
        super::drop::target::register(open.hwnd, Rc::downgrade(&open.cell));
        Some(open)
    }

    fn show(&mut self, open: &Open) {
        open.cell.borrow_mut().render();
        crate::trace::mark("pop.rendered");
        let probe = self.probe_ms.is_some();
        let quiet = probe || self.peek;
        // SAFETY: Our own window, shown without holding any state borrow.
        unsafe {
            let _ = ShowWindow(open.hwnd, if quiet { SW_SHOWNOACTIVATE } else { SW_SHOW });
        }
        if !quiet {
            activate(open.hwnd);
            // SAFETY: Plain foreground query.
            let focused = unsafe { GetForegroundWindow() } == open.hwnd;
            note(&format!("popup opened: {} items, focus {}", open.cell.borrow().slots.len(), if focused { "taken" } else { "refused by Windows" }));
            self.watch_dismiss(open.hwnd);
        }
        open.cell.borrow_mut().shown_at = Some(Instant::now());
        crate::trace::mark("pop.shown");
        self.trace_open(open, probe);
        self.animate_in(open);
    }

    fn trace_open(&mut self, open: &Open, probe: bool) {
        let (Some(t0), Some(ms)) = (self.request_at.take(), self.probe_ms) else { return };
        eprintln!("popup_open_ms={:.2}", t0.elapsed().as_secs_f64() * 1000.0);
        if probe {
            // SAFETY: Timer on our own popup window.
            unsafe { SetTimer(open.hwnd, PROBE_TIMER, ms, None) };
        }
    }

    fn animate_in(&self, open: &Open) {
        let anim = &self.shared.cfg.app.animation;
        let interval = refresh_interval_ms(self.shared.cfg.app.popup_view.refresh_fallback_ms);
        let frames = open.slide.map_or_else(Vec::new, |(fin, origin)| slide_frames(origin, fin, steps(anim.window_slide_in_ms, interval), expo_out));
        let w = open.cell.borrow();
        let min = w.content.map_or(0, |c| c.duration_ms());
        if frames.is_empty() && min == 0 {
            return;
        }
        spawn(AnimPlan {
            popup: open.hwnd.0 as isize, controller: self.controller.0 as isize, token: open.token, frames,
            min_duration: Duration::from_millis(u64::from(min)), slide_out: false, cancel: w.cancel.clone(),
        });
    }

    pub(super) fn content_anim(&self, how: &OpenHow) -> Option<ContentAnim> {
        let anim = &self.shared.cfg.app.animation;
        self.settings.enable_content_slide_animation.then(|| {
            let (horizontal, from) = content_slide(&how.geo, how.from_taskbar || how.is_sub, anim.content_translate_px as f32);
            ContentAnim { fade_ms: anim.content_fade_ms, translate_ms: anim.content_translate_ms, horizontal, from }
        })
    }

    /// Final position and, when sliding, the origin it slides in from.
    pub(super) fn positions(&self, how: &OpenHow, size: (i32, i32)) -> ((i32, i32), Option<Slide>) {
        let pos = &self.shared.cfg.app.position;
        let fin = match (how.is_sub, how.centered) {
            (true, _) => place_sub(how.cursor, size, &how.geo, pos),
            (false, true) => place_centered(size, &how.geo),
            (false, false) => place(how.cursor, size, &how.geo, pos),
        };
        let slide = how.slide.then(|| (fin, slide_origin(fin, size, &how.geo, &self.shared.cfg.app.popup_view)));
        (slide.map_or(fin, |(_, origin)| origin), slide)
    }

    pub(super) fn wrap(cell: super::window_state::PopupWindow) -> Rc<RefCell<super::window_state::PopupWindow>> {
        let rc = Rc::new(RefCell::new(cell));
        let hwnd = rc.borrow().hwnd;
        window::attach(hwnd, &rc);
        rc
    }
}
