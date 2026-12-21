//! Preview HWND: a hidden, topmost, never-activated tool window and its procedure trampoline.

use std::cell::RefCell;

use windows::core::PCWSTR;
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetWindowLongPtrW, LoadCursorW, RegisterClassW, SetWindowLongPtrW,
    GWLP_USERDATA, IDC_ARROW, WNDCLASSW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

use super::state::PreviewWindow;

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Creates the hidden preview window (sized and placed on each show).
pub fn create(class: &str) -> windows::core::Result<HWND> {
    let class = wide(class);
    let ex = WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE;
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
        CreateWindowExW(ex, PCWSTR(class.as_ptr()), PCWSTR(class.as_ptr()), WS_POPUP, 0, 0, 1, 1, None, None, HINSTANCE(module.0), None)
    }
}

/// Connects `cell` to `hwnd`; the caller keeps the `Rc` alive until `destroy`.
pub fn attach(hwnd: HWND, cell: &RefCell<PreviewWindow>) {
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
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const RefCell<PreviewWindow>;
    let Some(cell) = ptr.as_ref() else {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    };
    // A busy state (re-entrant message during show/hide) falls back to default handling
    let handled = cell.try_borrow_mut().ok().and_then(|mut w| w.handle(msg, wparam, lparam));
    handled.unwrap_or_else(|| DefWindowProcW(hwnd, msg, wparam, lparam))
}
