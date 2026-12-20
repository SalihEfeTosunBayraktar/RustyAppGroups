//! `Shell_NotifyIconW` wrappers.

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::HICON;

fn base(hwnd: HWND, uid: u32) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: uid,
        ..Default::default()
    }
}

fn full(hwnd: HWND, uid: u32, icon: HICON, tip: &str, callback: u32) -> NOTIFYICONDATAW {
    let mut data = base(hwnd, uid);
    data.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
    data.uCallbackMessage = callback;
    data.hIcon = icon;
    // The tip is already clamped below the buffer size, leaving the final NUL in place
    for (slot, unit) in data.szTip.iter_mut().zip(tip.encode_utf16()) {
        *slot = unit;
    }
    data
}

pub fn add(hwnd: HWND, uid: u32, icon: HICON, tip: &str, callback: u32) -> bool {
    // SAFETY: fully initialised NOTIFYICONDATAW with our own window.
    unsafe { Shell_NotifyIconW(NIM_ADD, &full(hwnd, uid, icon, tip, callback)) }.as_bool()
}

pub fn modify(hwnd: HWND, uid: u32, icon: HICON, tip: &str, callback: u32) -> bool {
    // SAFETY: as in `add`.
    unsafe { Shell_NotifyIconW(NIM_MODIFY, &full(hwnd, uid, icon, tip, callback)) }.as_bool()
}

pub fn delete(hwnd: HWND, uid: u32) {
    // SAFETY: removes one of our own icons; failure means it is already gone.
    unsafe {
        let _ = Shell_NotifyIconW(NIM_DELETE, &base(hwnd, uid));
    }
}
