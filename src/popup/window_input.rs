//! Message handling of a popup window: paint, mouse, wheel, keys, activation, theme changes.

use std::time::Instant;

use windows::Win32::Foundation::{LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::Graphics::Gdi::{ClientToScreen, InvalidateRect, ValidateRect};
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT};
use windows::Win32::UI::WindowsAndMessaging::*;

use super::actions::{post, Action, WM_POPUP_FRAME};
use super::draw::Hit;
use super::search::Key;
use super::window::{set_backdrop, set_dark};
use super::window_hover::HOVER_TIMER;
use super::window_keys::virtual_key;
use super::window_state::{Drag, Handled, PopupWindow};
use crate::ui_common::theme::{is_theme_setting, resolve};
use crate::ui_common::theme_registry::read_inputs;

pub const REVEAL_TIMER: usize = 1;
pub const FOCUS_TIMER: usize = 2;
pub const PROBE_TIMER: usize = 3;
const WHEEL_DELTA_F: f32 = 120.0;

fn xy(lparam: LPARAM) -> (i32, i32) {
    (i32::from(lparam.0 as u16 as i16), i32::from((lparam.0 >> 16) as u16 as i16))
}

impl PopupWindow {
    pub fn handle(&mut self, msg: u32, wparam: WPARAM, lparam: LPARAM) -> Handled {
        let done = Handled::Result(LRESULT(0));
        match msg {
            WM_PAINT => self.on_paint(),
            WM_POPUP_FRAME => {
                self.render();
                crate::trace::mark("pop.frame");
            }
            WM_ERASEBKGND => return Handled::Result(LRESULT(1)),
            WM_TIMER => self.on_timer(wparam.0),
            WM_MOUSEMOVE => self.on_move(xy(lparam)),
            WM_MOUSELEAVE => {
                (self.hover, self.tracking_leave) = (None, false);
                self.hover_changed();
                self.invalidate();
            }
            WM_LBUTTONDOWN => self.on_down(xy(lparam)),
            WM_LBUTTONUP => self.on_up(xy(lparam)),
            WM_RBUTTONUP => return self.on_right(xy(lparam)),
            WM_MOUSEWHEEL => self.on_wheel(((wparam.0 >> 16) as u16 as i16) as f32),
            WM_KEYDOWN => match virtual_key(wparam.0) {
                Some(key) => self.on_key(key),
                None => return Handled::Default,
            },
            WM_CHAR => {
                if let Some(c) = char::from_u32(wparam.0 as u32) {
                    self.on_key(Key::Char(c));
                }
            }
            WM_ACTIVATE if (wparam.0 & 0xFFFF) as u32 == WA_INACTIVE => post(Action::Deactivated { token: self.token, other: lparam.0 }),
            WM_ACTIVATE => {
                post(Action::Activated { token: self.token });
                // DefWindowProc gives the activated window the keyboard focus
                return Handled::Default;
            }
            WM_SETTINGCHANGE => self.on_setting(lparam),
            _ => return Handled::Default,
        }
        done
    }

    pub fn invalidate(&self) {
        // SAFETY: Our own window.
        unsafe {
            let _ = InvalidateRect(self.hwnd, None, false);
        }
    }

    fn dip(&self, (x, y): (i32, i32)) -> (f32, f32) {
        (x as f32 / self.scale, y as f32 / self.scale)
    }

    fn hit(&self, pt: (i32, i32)) -> Option<Hit> {
        let (x, y) = self.dip(pt);
        let y = y - self.field_view(Instant::now()).shift;
        if self.layout.on_edit(x, y) {
            return Some(Hit::Edit);
        }
        if self.layout.header.as_ref().is_some_and(|h| h.text.contains(x, y)) {
            return Some(Hit::Name);
        }
        self.layout.cell_at(x, y, self.scroll).map(Hit::Cell)
    }

    fn on_paint(&mut self) {
        let fading = self.render();
        // SAFETY: Our own window; validating ends the WM_PAINT cycle.
        unsafe {
            let _ = ValidateRect(self.hwnd, None);
            if fading {
                SetTimer(self.hwnd, REVEAL_TIMER, self.shared.cfg.app.popup_view.refresh_fallback_ms, None);
            }
        }
    }

    fn on_timer(&mut self, id: usize) {
        match id {
            FOCUS_TIMER => return post(Action::FocusPoll),
            PROBE_TIMER => return post(Action::Close),
            HOVER_TIMER => return self.hover_due(),
            id if self.on_field_timer(id) => return,
            _ => {}
        }
        if !self.render() {
            // SAFETY: Our own timer.
            unsafe {
                let _ = KillTimer(self.hwnd, REVEAL_TIMER);
            }
        }
    }

    fn track_leave(&mut self) {
        if self.tracking_leave {
            return;
        }
        let mut tme = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: self.hwnd, dwHoverTime: 0 };
        // SAFETY: Sized struct for our own window.
        self.tracking_leave = unsafe { TrackMouseEvent(&mut tme) }.is_ok();
    }

    fn on_move(&mut self, pt: (i32, i32)) {
        self.track_leave();
        if let Some(drag) = self.drag {
            return self.on_drag(drag, pt);
        }
        let hover = self.hit(pt);
        if hover != self.hover {
            self.hover = hover;
            self.hover_changed();
            self.invalidate();
        }
    }

    fn on_drag(&mut self, mut drag: Drag, pt: (i32, i32)) {
        let threshold = self.shared.cfg.app.popup_view.drag_threshold_px;
        if !drag.active && ((pt.0 - drag.start.0).abs() > threshold || (pt.1 - drag.start.1).abs() > threshold) {
            (drag.active, self.pressed) = (true, None);
        }
        if drag.active {
            if let Some(Hit::Cell(target)) = self.hit(pt).filter(|h| *h != Hit::Cell(drag.current)) {
                self.move_slot(drag.current, target);
                drag.current = target;
                self.hover = Some(Hit::Cell(target));
                self.invalidate();
            }
        }
        self.drag = Some(drag);
    }

    fn on_down(&mut self, pt: (i32, i32)) {
        self.pressed = self.hit(pt);
        self.hover_changed();
        if let (Some(Hit::Cell(i)), true) = (self.pressed, self.reorder_allowed && self.search.query.is_empty()) {
            self.drag = Some(Drag { current: i, start: pt, active: false });
        }
        // SAFETY: Capture for our own window until button up.
        unsafe { SetCapture(self.hwnd) };
        self.invalidate();
    }

    fn on_up(&mut self, pt: (i32, i32)) {
        // SAFETY: Releases our own capture.
        unsafe {
            let _ = ReleaseCapture();
        }
        let (pressed, drag) = (self.pressed.take(), self.drag.take());
        match (drag, pressed, self.hit(pt)) {
            (Some(d), _, _) if d.active => post(Action::Reordered { token: self.token, order: self.slots.iter().map(|s| s.item.path.clone()).collect() }),
            (_, Some(Hit::Cell(i)), Some(Hit::Cell(j))) if i == j => post(Action::ItemClick { token: self.token, index: i }),
            (_, Some(Hit::Edit), Some(Hit::Edit)) => post(Action::Edit { token: self.token }),
            (_, Some(Hit::Name), Some(Hit::Name)) => self.open_field(),
            _ => {}
        }
        self.invalidate();
    }

    fn on_right(&mut self, pt: (i32, i32)) -> Handled {
        let Some(Hit::Cell(index)) = self.hit(pt) else { return Handled::Result(LRESULT(0)) };
        let mut screen = POINT { x: pt.0, y: pt.1 };
        // SAFETY: Our own window and a stack point.
        unsafe {
            let _ = ClientToScreen(self.hwnd, &mut screen);
        }
        Handled::Menu { index, x: screen.x, y: screen.y }
    }

    fn on_wheel(&mut self, delta: f32) {
        let step = self.shared.cfg.app.popup_view.scroll_step;
        self.scroll = (self.scroll - delta / WHEEL_DELTA_F * step).clamp(0.0, self.layout.max_scroll);
        self.invalidate();
    }

    fn on_setting(&mut self, lparam: LPARAM) {
        let name = (lparam.0 != 0).then(|| {
            // SAFETY: WM_SETTINGCHANGE passes a NUL-terminated UTF-16 string or null.
            unsafe { windows::core::PCWSTR(lparam.0 as *const u16).to_string().unwrap_or_default() }
        });
        if !is_theme_setting(name.as_deref()) {
            return;
        }
        let cfg = &self.shared.cfg;
        let inputs = read_inputs(&cfg.app.popup_view);
        self.theme = resolve(self.theme_mode, self.accent_setting, &inputs, cfg.theme.accent_tint_opacity);
        set_dark(self.hwnd, self.theme.dark);
        self.backdrop = set_backdrop(self.hwnd, self.theme.transparency);
        self.invalidate();
    }
}
