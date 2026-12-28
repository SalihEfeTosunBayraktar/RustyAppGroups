//! Window procedure of form windows. Screen effects that open modal UI run after the state borrow
//! is released, so re-entrant messages during menus, dialogs and drags stay safe.

use std::cell::RefCell;

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{BeginPaint, EndPaint, InvalidateRect, PAINTSTRUCT};
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, SetFocus, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT, VK_F4};
use windows::Win32::UI::WindowsAndMessaging::*;

use super::keys::{on_key, recorded};
use super::screen::{AppRequest, Event};
use super::window::set_dark;
use super::window_state::{FormWindow, WM_FORMS_DROP, WM_FORMS_IMAGE, WM_FORMS_THEME};
use super::effects::run_effect;
use super::{ole, requests};

pub type FormCell = RefCell<FormWindow>;

pub fn invalidate(hwnd: HWND) {
    // SAFETY: Our own window.
    unsafe {
        let _ = InvalidateRect(hwnd, None, false);
    }
}

fn point(lparam: LPARAM) -> (i32, i32) {
    ((lparam.0 & 0xFFFF) as i16 as i32, ((lparam.0 >> 16) & 0xFFFF) as i16 as i32)
}

/// Lets the screen handle `event`, then runs its effects.
pub fn dispatch(hwnd: HWND, cell: &FormCell, event: Event) {
    let effects = match cell.try_borrow_mut() {
        Ok(mut w) => w.screen.handle(event),
        Err(_) => return,
    };
    for effect in effects {
        if let Some(next) = run_effect(hwnd, cell, effect) {
            dispatch(hwnd, cell, next);
        }
    }
    invalidate(hwnd);
}

fn mouse(hwnd: HWND, cell: &FormCell, msg: u32, lparam: LPARAM) -> Option<Event> {
    let mut w = cell.try_borrow_mut().ok()?;
    let (x, y) = point(lparam);
    let (dx, dy) = w.dip(x, y);
    let frame = w.frame();
    let threshold = w.cfg.app.forms.drag_threshold;
    match msg {
        WM_MOUSEMOVE => {
            if !w.tracking_leave {
                let mut tme = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
                // SAFETY: Valid struct for our own window.
                w.tracking_leave = unsafe { TrackMouseEvent(&mut tme) }.is_ok();
            }
            w.inter.mouse_move(&frame, dx, dy, threshold)
        }
        WM_LBUTTONDOWN => {
            // SAFETY: Capture and keyboard focus for our own window.
            unsafe {
                SetCapture(hwnd);
                let _ = SetFocus(hwnd);
            }
            w.inter.mouse_down(&frame, dx, dy)
        }
        _ => {
            // SAFETY: Releases the capture taken on button down.
            unsafe {
                let _ = ReleaseCapture();
            }
            w.inter.mouse_up(&frame, dx, dy)
        }
    }
}

fn paint(hwnd: HWND, cell: &FormCell) {
    let mut ps = PAINTSTRUCT::default();
    // SAFETY: BeginPaint/EndPaint pair on our own window.
    unsafe {
        BeginPaint(hwnd, &mut ps);
        if let Ok(mut w) = cell.try_borrow_mut() {
            w.paint();
        }
        let _ = EndPaint(hwnd, &ps);
    }
}

fn on_dpi(hwnd: HWND, cell: &FormCell, lparam: LPARAM) {
    // SAFETY: WM_DPICHANGED passes the suggested window rectangle in lparam.
    let r = unsafe { *(lparam.0 as *const RECT) };
    if let Ok(mut w) = cell.try_borrow_mut() {
        w.on_dpi();
    }
    // SAFETY: Our own window.
    unsafe {
        let _ = SetWindowPos(hwnd, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
    }
}

fn min_size(cell: &FormCell, lparam: LPARAM) {
    let Ok(w) = cell.try_borrow() else { return };
    let (min, s) = (w.cfg.app.forms.min_size, w.scale());
    // SAFETY: WM_GETMINMAXINFO passes a valid MINMAXINFO.
    let info = unsafe { &mut *(lparam.0 as *mut MINMAXINFO) };
    info.ptMinTrackSize = POINT { x: (min[0] * s) as i32, y: (min[1] * s) as i32 };
}

fn wheel(cell: &FormCell, wparam: WPARAM) {
    if let Ok(mut w) = cell.try_borrow_mut() {
        let notches = ((wparam.0 >> 16) & 0xFFFF) as i16 as f32 / WHEEL_DELTA as f32;
        let (frame, step) = (w.frame(), w.cfg.app.forms.scroll_step);
        w.inter.wheel(&frame, notches, step);
    }
}

/// One-shot timers: killed when they fire.
fn timer(hwnd: HWND, wparam: WPARAM) -> Event {
    // SAFETY: Our own window's timer.
    unsafe {
        let _ = KillTimer(hwnd, wparam.0);
    }
    Event::Timer(wparam.0 as u32)
}

fn records_keys(cell: &FormCell) -> bool {
    // A text box clicked meanwhile types as usual
    cell.try_borrow().is_ok_and(|w| w.screen.records_keys() && w.inter.text.is_none())
}

fn handle(hwnd: HWND, cell: &FormCell, msg: u32, wparam: WPARAM, lparam: LPARAM) -> Option<LRESULT> {
    let mut event = None;
    match msg {
        WM_PAINT => {
            // Re-invalidating here would keep WM_PAINT pending forever and starve the thread's
            // WM_TIMERs (the resident's taskbar peek poll runs on this thread)
            paint(hwnd, cell);
            return Some(LRESULT(0));
        }
        WM_ERASEBKGND => return Some(LRESULT(1)),
        WM_SIZE => cell.try_borrow_mut().ok()?.on_resize(),
        WM_GETMINMAXINFO => min_size(cell, lparam),
        WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP => event = mouse(hwnd, cell, msg, lparam),
        WM_MOUSELEAVE => {
            let mut w = cell.try_borrow_mut().ok()?;
            (w.tracking_leave, w.inter.hover) = (false, None);
        }
        WM_MOUSEWHEEL => wheel(cell, wparam),
        WM_KEYDOWN | WM_SYSKEYDOWN | WM_CHAR | WM_SYSCHAR | WM_SYSKEYUP if records_keys(cell) => {
            let pressed = matches!(msg, WM_KEYDOWN | WM_SYSKEYDOWN);
            event = pressed.then(|| recorded(wparam.0 as u16)).flatten().map(Event::Keys);
            // Alt+F4 still closes; everything else is swallowed (no menu mode, no beep)
            if msg == WM_SYSKEYDOWN && event.is_none() && wparam.0 == usize::from(VK_F4.0) {
                return None;
            }
        }
        // The character of an Alt shortcut recorded a moment ago would beep
        WM_SYSCHAR if wparam.0 != usize::from(b' ') => return Some(LRESULT(0)),
        WM_KILLFOCUS if records_keys(cell) => event = Some(Event::Escape),
        WM_CHAR | WM_KEYDOWN => event = on_key(cell, msg, wparam),
        WM_TIMER => event = Some(timer(hwnd, wparam)),
        WM_FORMS_IMAGE => {
            if !cell.try_borrow_mut().ok()?.on_images() {
                return Some(LRESULT(0));
            }
        }
        WM_FORMS_DROP => {
            let items: Vec<_> = cell.try_borrow().ok()?.drops.as_ref().map(|rx| rx.try_iter().flatten().collect()).unwrap_or_default();
            event = (!items.is_empty()).then_some(Event::Dropped(items));
        }
        WM_FORMS_THEME => {
            let dark = wparam.0 != 0;
            cell.try_borrow_mut().ok()?.dark = dark;
            set_dark(hwnd, dark);
        }
        WM_DPICHANGED => on_dpi(hwnd, cell, lparam),
        WM_CLOSE => {
            // SAFETY: Our own window.
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
            return Some(LRESULT(0));
        }
        WM_DESTROY => ole::revoke(hwnd),
        _ => return None,
    }
    match event {
        Some(e) => dispatch(hwnd, cell, e),
        None => invalidate(hwnd),
    }
    Some(LRESULT(0))
}

/// Window procedure of form windows.
///
/// # Safety
/// Called by the system for windows of the form class only; USERDATA holds the `FormCell`.
pub unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut FormCell;
    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    if msg == WM_NCDESTROY {
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
        drop(Box::from_raw(ptr));
        requests::push(AppRequest::WindowClosed);
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    match handle(hwnd, &*ptr, msg, wparam, lparam) {
        Some(result) if msg != WM_SIZE && msg != WM_GETMINMAXINFO => result,
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
