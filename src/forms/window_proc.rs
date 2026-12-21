//! Window procedure of form windows. Screen effects that open modal UI run after the state borrow
//! is released, so re-entrant messages during menus, dialogs and drags stay safe.

use std::cell::RefCell;

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{BeginPaint, ClientToScreen, EndPaint, InvalidateRect, PAINTSTRUCT};
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, SetFocus, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT};
use windows::Win32::UI::WindowsAndMessaging::*;

use super::keys::on_key;
use super::screen::{AppRequest, Effect, Event};
use super::window_state::{FormWindow, WM_FORMS_DROP, WM_FORMS_IMAGE};
use super::{native, ole, requests};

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

fn anchor_point(hwnd: HWND, cell: &FormCell, anchor: u32) -> Option<(i32, i32)> {
    let w = cell.try_borrow().ok()?;
    let frame = w.frame();
    let (area, node, index) = frame.find(anchor)?;
    let rect = frame.section(area).boxes.get(node)?.controls.get(index)?.rect;
    let (scale, dy) = (w.scale(), frame.offset(area, w.inter.scroll));
    let mut pt = POINT { x: (rect.left * scale) as i32, y: ((rect.bottom + dy) * scale) as i32 };
    // SAFETY: Our own window and a stack point.
    unsafe {
        let _ = ClientToScreen(hwnd, &mut pt);
    }
    Some((pt.x, pt.y))
}

fn run_effect(hwnd: HWND, cell: &FormCell, effect: Effect) -> Option<Event> {
    match effect {
        Effect::Menu { tag, anchor, items } => {
            let at = anchor_point(hwnd, cell, anchor)?;
            native::track_menu(hwnd, &items, at).map(|pick| Event::Menu { tag, pick })
        }
        Effect::OpenFiles { tag, filter, multi, folders } => {
            let paths = native::open_files(hwnd, &filter, multi, folders);
            (!paths.is_empty()).then_some(Event::Files { tag, paths })
        }
        Effect::SaveFile { tag, filter, name } => native::save_file(hwnd, &filter, &name).map(|path| Event::SaveTo { tag, path }),
        Effect::Confirm { tag, title, body } => Some(Event::Confirm { tag, yes: native::confirm(hwnd, &title, &body) }),
        Effect::Message { title, body } => {
            native::message(hwnd, &title, &body);
            None
        }
        Effect::DragOut(path) => {
            // SAFETY: Ends our capture before the OLE modal loop takes the mouse.
            unsafe {
                let _ = ReleaseCapture();
            }
            ole::drag_out(&path);
            None
        }
        Effect::Timer { id, ms } => {
            // SAFETY: Timer on our own window; WM_TIMER kills it again.
            unsafe { SetTimer(hwnd, id as usize, ms, None) };
            None
        }
        Effect::OpenPath(target) => {
            native::open_path(&target);
            None
        }
        Effect::Request(request) => {
            requests::push(request);
            None
        }
        Effect::Retitle => {
            let title = cell.try_borrow().ok()?.screen.title();
            let wide: Vec<u16> = title.encode_utf16().chain(std::iter::once(0)).collect();
            // SAFETY: NUL-terminated title for our own window.
            unsafe {
                let _ = SetWindowTextW(hwnd, windows::core::PCWSTR(wide.as_ptr()));
            }
            None
        }
        Effect::Close => {
            // Deferred: destroying now would free the state while it is still borrowed up the stack
            // SAFETY: Posting to our own window.
            unsafe {
                let _ = PostMessageW(hwnd, WM_CLOSE, WPARAM(0), LPARAM(0));
            }
            None
        }
    }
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
            w.inter.mouse_down(&frame, dx, dy);
            None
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

fn handle(hwnd: HWND, cell: &FormCell, msg: u32, wparam: WPARAM, lparam: LPARAM) -> Option<LRESULT> {
    let mut event = None;
    match msg {
        WM_PAINT => paint(hwnd, cell),
        WM_ERASEBKGND => return Some(LRESULT(1)),
        WM_SIZE => cell.try_borrow_mut().ok()?.on_resize(),
        WM_GETMINMAXINFO => min_size(cell, lparam),
        WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP => event = mouse(hwnd, cell, msg, lparam),
        WM_MOUSELEAVE => {
            let mut w = cell.try_borrow_mut().ok()?;
            (w.tracking_leave, w.inter.hover) = (false, None);
        }
        WM_MOUSEWHEEL => {
            let mut w = cell.try_borrow_mut().ok()?;
            let notches = ((wparam.0 >> 16) & 0xFFFF) as i16 as f32 / WHEEL_DELTA as f32;
            let (frame, step) = (w.frame(), w.cfg.app.forms.scroll_step);
            w.inter.wheel(&frame, notches, step);
        }
        WM_CHAR | WM_KEYDOWN => event = on_key(cell, msg, wparam),
        WM_TIMER => {
            // SAFETY: One-shot timers: killed when they fire.
            unsafe {
                let _ = KillTimer(hwnd, wparam.0);
            }
            event = Some(Event::Timer(wparam.0 as u32));
        }
        WM_FORMS_IMAGE => {
            if !cell.try_borrow_mut().ok()?.on_images() {
                return Some(LRESULT(0));
            }
        }
        WM_FORMS_DROP => {
            let items: Vec<_> = cell.try_borrow().ok()?.drops.as_ref().map(|rx| rx.try_iter().flatten().collect()).unwrap_or_default();
            event = (!items.is_empty()).then_some(Event::Dropped(items));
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
