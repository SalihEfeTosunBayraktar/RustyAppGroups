//! Requests from form windows to the resident app. All windows live on the resident's UI thread,
//! so a thread-local queue plus a wake-up message to the controller window is enough.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

use super::screen::AppRequest;

/// Posted to the controller when requests are queued.
pub const WM_FORMS_REQUEST: u32 = WM_APP + 0x60;

thread_local! {
    static QUEUE: RefCell<VecDeque<AppRequest>> = const { RefCell::new(VecDeque::new()) };
    static CONTROLLER: Cell<isize> = const { Cell::new(0) };
}

pub fn set_controller(hwnd: HWND) {
    CONTROLLER.with(|c| c.set(hwnd.0 as isize));
}

pub fn push(request: AppRequest) {
    QUEUE.with(|q| q.borrow_mut().push_back(request));
    let controller = CONTROLLER.with(Cell::get);
    if controller != 0 {
        // SAFETY: Posting to the resident's own window.
        unsafe {
            let _ = PostMessageW(HWND(controller as *mut _), WM_FORMS_REQUEST, WPARAM(0), LPARAM(0));
        }
    }
}

pub fn drain() -> Vec<AppRequest> {
    QUEUE.with(|q| q.borrow_mut().drain(..).collect())
}
