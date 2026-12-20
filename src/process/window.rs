//! The resident instance's hidden top-level window (top-level so it receives `TaskbarCreated`).

use windows::core::PCWSTR;
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, GetWindowLongPtrW, RegisterClassW, SetWindowLongPtrW, CREATESTRUCTW,
    CW_USEDEFAULT, GWLP_USERDATA, WINDOW_EX_STYLE, WM_NCCREATE, WM_NCDESTROY, WNDCLASSW, WS_POPUP,
};

use super::ipc::wide;
use super::resident_events::ResidentApp;
use crate::AppError;

/// Creates the window; `app` is owned by the window until WM_NCDESTROY.
pub fn create(class: &str, app: Box<ResidentApp>) -> Result<HWND, AppError> {
    let class_w = wide(class);
    let err = |e: windows::core::Error| AppError::Config(format!("message window: {e}"));
    // SAFETY: standard class registration and creation; `app` pointer travels via CREATESTRUCT.
    unsafe {
        let module = GetModuleHandleW(None).map_err(err)?;
        let wc = WNDCLASSW {
            lpfnWndProc: Some(proc),
            hInstance: HINSTANCE(module.0),
            lpszClassName: PCWSTR(class_w.as_ptr()),
            ..Default::default()
        };
        RegisterClassW(&wc);
        let raw = Box::into_raw(app);
        let created = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            PCWSTR(class_w.as_ptr()),
            PCWSTR(class_w.as_ptr()),
            WS_POPUP,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            0,
            0,
            None,
            None,
            HINSTANCE(module.0),
            Some(raw.cast()),
        );
        created.map_err(|e| {
            drop(Box::from_raw(raw));
            err(e)
        })
    }
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if msg == WM_NCCREATE {
        let cs = &*(lparam.0 as *const CREATESTRUCTW);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, cs.lpCreateParams as isize);
        // Hand the window to the app so its tray can register against it
        if let Some(app) = (cs.lpCreateParams as *mut ResidentApp).as_mut() {
            app.attach(hwnd);
        }
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut ResidentApp;
    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    if msg == WM_NCDESTROY {
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
        drop(Box::from_raw(ptr));
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    match (*ptr).handle(hwnd, msg, wparam, lparam) {
        Some(result) => result,
        None => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
