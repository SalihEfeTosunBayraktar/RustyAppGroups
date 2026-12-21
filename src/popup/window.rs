//! Popup HWND: class, creation at final size, DWM look, and the window procedure trampoline.

use std::cell::RefCell;
use std::ffi::c_void;

use windows::core::PCWSTR;
use windows::Win32::Foundation::{BOOL, COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DwmExtendFrameIntoClientArea, DwmSetWindowAttribute, DWMSBT_TRANSIENTWINDOW, DWMWA_SYSTEMBACKDROP_TYPE,
    DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DWMWINDOWATTRIBUTE,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::MARGINS;
use windows::Win32::UI::WindowsAndMessaging::*;

use super::menu::run_menu;
use super::window_state::{Handled, PopupWindow};

pub struct CreateParams<'a> {
    pub class: &'a str,
    pub pos: (i32, i32),
    pub size: (i32, i32),
    pub topmost: bool,
    /// Invisible, click-through and never activated (latency/RAM probes).
    pub probe: bool,
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Creates the hidden popup window at its final size.
pub fn create(p: &CreateParams) -> windows::core::Result<HWND> {
    let class = wide(p.class);
    let mut ex = WS_EX_TOOLWINDOW;
    if p.topmost {
        ex |= WS_EX_TOPMOST;
    }
    if p.probe {
        ex |= WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE;
    }
    // SAFETY: Class registration (repeat registration fails harmlessly) and window creation with live strings.
    unsafe {
        let module = GetModuleHandleW(None)?;
        let wc = WNDCLASSW {
            lpfnWndProc: Some(proc),
            hInstance: HINSTANCE(module.0),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: PCWSTR(class.as_ptr()),
            ..Default::default()
        };
        RegisterClassW(&wc);
        let hwnd = CreateWindowExW(ex, PCWSTR(class.as_ptr()), PCWSTR(class.as_ptr()), WS_POPUP, p.pos.0, p.pos.1, p.size.0, p.size.1, None, None, HINSTANCE(module.0), None)?;
        if p.probe {
            SetLayeredWindowAttributes(hwnd, COLORREF(0), 0, LWA_ALPHA)?;
        }
        Ok(hwnd)
    }
}

fn set_attr<T>(hwnd: HWND, attr: DWMWINDOWATTRIBUTE, value: &T) -> bool {
    // SAFETY: `value` is a live attribute value of the size passed.
    unsafe { DwmSetWindowAttribute(hwnd, attr, std::ptr::from_ref(value).cast::<c_void>(), std::mem::size_of::<T>() as u32) }.is_ok()
}

/// Rounded corners, dark/light frame and the acrylic (transient window) backdrop. Returns whether
/// the backdrop is active; without it the popup paints its own surface.
pub fn apply_dwm(hwnd: HWND, dark: bool) -> bool {
    set_attr(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &DWMWCP_ROUND);
    set_dark(hwnd, dark);
    if !set_attr(hwnd, DWMWA_SYSTEMBACKDROP_TYPE, &DWMSBT_TRANSIENTWINDOW) {
        return false;
    }
    let margins = MARGINS { cxLeftWidth: -1, cxRightWidth: -1, cyTopHeight: -1, cyBottomHeight: -1 };
    // SAFETY: Extends the DWM frame over the client area so the backdrop shows through.
    unsafe { DwmExtendFrameIntoClientArea(hwnd, &margins) }.is_ok()
}

pub fn set_dark(hwnd: HWND, dark: bool) {
    set_attr(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, &BOOL::from(dark));
}

/// Connects `cell` to `hwnd`; the caller keeps the `Rc` alive until `destroy`.
pub fn attach(hwnd: HWND, cell: &RefCell<PopupWindow>) {
    // SAFETY: Stores a pointer that stays valid until `destroy` clears it.
    unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, std::ptr::from_ref(cell) as isize) };
}

/// Disconnects the state first, then destroys the window.
pub fn destroy(hwnd: HWND) {
    // SAFETY: Our own window; after clearing USERDATA the procedure no longer touches the state.
    unsafe {
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
        let _ = DestroyWindow(hwnd);
    }
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const RefCell<PopupWindow>;
    let Some(cell) = ptr.as_ref() else {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    };
    // A busy state (re-entrant message) falls back to default handling
    let handled = match cell.try_borrow_mut() {
        Ok(mut window) => window.handle(msg, wparam, lparam),
        Err(_) => Handled::Default,
    };
    match handled {
        Handled::Result(r) => r,
        Handled::Default => DefWindowProcW(hwnd, msg, wparam, lparam),
        Handled::Menu { index, x, y } => {
            run_menu(hwnd, cell, index, (x, y));
            LRESULT(0)
        }
    }
}
