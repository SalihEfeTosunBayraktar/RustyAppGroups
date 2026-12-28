//! The window side of the search field (Q42): timers for the morph, the caret and the idle time,
//! and the growth of a popup without a header. No timer runs while the field is closed.

use std::time::{Duration, Instant};

use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Direct2D::Common::D2D_SIZE_U;
use windows::Win32::UI::WindowsAndMessaging::{
    GetCaretBlinkTime, GetWindowRect, KillTimer, SetTimer, SetWindowPos, SystemParametersInfoW, SPI_GETCLIENTAREAANIMATION,
    SWP_NOACTIVATE, SWP_NOZORDER, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
};

use super::draw::FieldView;
use super::field::Timing;
use super::monitor::geo_at;
use super::placement::Edge;
use super::window_state::PopupWindow;

pub const MORPH_TIMER: usize = 10;
pub const IDLE_TIMER: usize = 11;
pub const CARET_TIMER: usize = 12;
/// Windows timers may fire a few milliseconds early.
const TIMER_SLACK: Duration = Duration::from_millis(60);

/// The band a popup without a header grew by.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Grow {
    /// Upwards: the items stay where they are on screen. Else they move down.
    pub up: bool,
    pub px: i32,
    pub dip: f32,
}

/// Grow away from the taskbar, upwards unless it sits at the top or there is no room above.
pub fn grows_up(window_top: i32, extra: i32, work_top: i32, taskbar_on_top: bool) -> bool {
    !taskbar_on_top && window_top - extra >= work_top
}

/// Windows' own "Animation effects" switch.
pub fn windows_animations() -> bool {
    let mut on = windows::Win32::Foundation::BOOL(1);
    let flags = SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0);
    // SAFETY: Reads one BOOL into a live variable.
    let read = unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some(std::ptr::from_mut(&mut on).cast()), flags) };
    read.is_err() || on.as_bool()
}

impl PopupWindow {
    pub(super) fn timing(&self) -> Timing {
        let cfg = &self.shared.cfg.app.popup_view.search;
        let morph = if self.animate_field { cfg.morph_ms } else { 0 };
        Timing { morph: Duration::from_millis(morph.into()), idle: Duration::from_millis(cfg.idle_ms.into()) }
    }

    pub(super) fn field_view(&self, now: Instant) -> FieldView {
        let t = self.field.progress(now, self.timing());
        let (extra, shift) = self.grown.map_or((0.0, 0.0), |g| (g.dip, if g.up { g.dip } else { g.dip * t }));
        FieldView { t, extra, shift, caret: self.caret_on && self.field.is_open() }
    }

    /// A key or a click on the name: the field is open and its idle time starts over.
    pub(super) fn open_field(&mut self) {
        self.field.touched(!self.search.query.is_empty(), Instant::now(), self.timing());
        self.caret_on = true;
        self.field_changed();
    }

    pub(super) fn close_field(&mut self) {
        self.field.close(Instant::now(), self.timing());
        self.field_changed();
    }

    pub(super) fn timer(&self, id: usize, ms: Option<u32>) {
        // SAFETY: Timers on our own window; setting one again restarts it.
        unsafe {
            match ms {
                Some(ms) => {
                    SetTimer(self.hwnd, id, ms, None);
                }
                None => {
                    let _ = KillTimer(self.hwnd, id);
                }
            }
        }
    }

    fn field_changed(&mut self) {
        let (now, t) = (Instant::now(), self.timing());
        if self.field.is_open() && self.layout.header.is_none() && self.grown.is_none() {
            self.grow();
        }
        let animating = self.field.animating(now, t);
        self.timer(MORPH_TIMER, animating.then_some(self.shared.cfg.app.popup_view.refresh_fallback_ms));
        self.timer(IDLE_TIMER, self.field.waiting().then_some(t.idle.as_millis() as u32));
        // SAFETY: Plain system query; INFINITE or 0 means the caret does not blink.
        let blink = unsafe { GetCaretBlinkTime() };
        self.timer(CARET_TIMER, (self.field.is_open() && blink != 0 && blink != u32::MAX).then_some(blink));
        if !self.field.is_open() && !animating {
            self.shrink();
        }
        self.invalidate();
    }

    /// One of the field's timers; false for any other id.
    pub(super) fn on_field_timer(&mut self, id: usize) -> bool {
        match id {
            MORPH_TIMER => {
                if !self.field.animating(Instant::now(), self.timing()) {
                    self.field_changed();
                }
                self.render();
            }
            IDLE_TIMER => {
                if self.field.expire(Instant::now() + TIMER_SLACK, self.timing()) {
                    self.field_changed();
                }
            }
            CARET_TIMER => {
                self.caret_on = !self.caret_on;
                self.invalidate();
            }
            _ => return false,
        }
        true
    }

    fn rect(&self) -> RECT {
        let mut rc = RECT::default();
        // SAFETY: Our own window.
        unsafe {
            let _ = GetWindowRect(self.hwnd, &mut rc);
        }
        rc
    }

    /// Moves and sizes the window and its render target together.
    fn place_window(&mut self, rc: RECT) {
        let (w, h) = (rc.right - rc.left, rc.bottom - rc.top);
        // SAFETY: Our own window, without z-order or activation change.
        unsafe {
            let _ = SetWindowPos(self.hwnd, None, rc.left, rc.top, w, h, SWP_NOZORDER | SWP_NOACTIVATE);
        }
        self.resize_target(D2D_SIZE_U { width: w.max(1) as u32, height: h.max(1) as u32 });
        self.render();
    }

    fn grow(&mut self) {
        let px = (self.shared.cfg.app.popup_view.search.band_height * self.scale).round() as i32;
        let mut rc = self.rect();
        let geo = geo_at((rc.left + rc.right) / 2, (rc.top + rc.bottom) / 2);
        let up = grows_up(rc.top, px, geo.work.top, geo.appbar_edge == Edge::Top);
        self.grown = Some(Grow { up, px, dip: px as f32 / self.scale });
        if up {
            rc.top -= px;
        } else {
            rc.bottom += px;
        }
        self.place_window(rc);
    }

    fn shrink(&mut self) {
        let Some(g) = self.grown.take() else { return };
        let mut rc = self.rect();
        if g.up {
            rc.top += g.px;
        } else {
            rc.bottom -= g.px;
        }
        self.place_window(rc);
    }
}
