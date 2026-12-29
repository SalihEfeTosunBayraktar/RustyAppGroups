//! Win32 plumbing for single-instance detection and `WM_COPYDATA` forwarding.
//! Deliberately light: no COM, no graphics, no config beyond `app.toml`.

use std::ffi::c_void;

use windows::core::PCWSTR;
use windows::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE, HWND, LPARAM, WPARAM};
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::WindowsAndMessaging::{AllowSetForegroundWindow, FindWindowW, GetWindowThreadProcessId, SendMessageTimeoutW, SMTO_ABORTIFHUNG, WM_COPYDATA};

use super::message::to_utf16;

pub fn wide(text: &str) -> Vec<u16> {
    to_utf16(text)
}

/// Finds the resident instance's hidden window by class name.
pub fn find_resident(class: &str) -> Option<HWND> {
    let class = wide(class);
    // SAFETY: `class` is NUL-terminated and outlives the call.
    unsafe { FindWindowW(PCWSTR(class.as_ptr()), PCWSTR::null()) }.ok()
}

/// Lets the resident take the focus. The click started this helper, so only the helper has that
/// right; without it Windows may refuse to focus the popup.
pub fn pass_foreground(target: HWND) {
    let mut pid = 0;
    // SAFETY: Plain window query; a failed grant only leaves the focus where it is.
    unsafe {
        GetWindowThreadProcessId(target, Some(&mut pid));
        let _ = AllowSetForegroundWindow(pid);
    }
}

/// Sends one UTF-16 payload; false when the window is gone, hung, or timed out.
pub fn send_payload(target: HWND, payload: &str, copydata_id: usize, timeout_ms: u32) -> bool {
    let data = wide(payload);
    let cds = COPYDATASTRUCT {
        dwData: copydata_id,
        cbData: (data.len() * std::mem::size_of::<u16>()) as u32,
        lpData: data.as_ptr() as *mut c_void,
    };
    let mut result = 0usize;
    // SAFETY: `cds` and `data` stay alive for the synchronous send.
    let reply = unsafe {
        SendMessageTimeoutW(
            target,
            WM_COPYDATA,
            WPARAM(0),
            LPARAM(&cds as *const COPYDATASTRUCT as isize),
            SMTO_ABORTIFHUNG,
            timeout_ms,
            Some(&mut result),
        )
    };
    reply.0 != 0
}

/// Named mutex held for the life of the resident instance.
pub struct InstanceGuard(HANDLE);

impl Drop for InstanceGuard {
    fn drop(&mut self) {
        // SAFETY: handle came from CreateMutexW and is closed exactly once.
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

/// Result of trying to become the resident instance.
pub enum Claim {
    Owner(InstanceGuard),
    /// Another process already owns the mutex.
    Taken,
}

pub fn claim_instance(mutex_name: &str) -> Option<Claim> {
    let name = wide(mutex_name);
    // SAFETY: `name` is NUL-terminated; the returned handle is wrapped in a guard.
    let handle = unsafe { CreateMutexW(None, true, PCWSTR(name.as_ptr())) }.ok()?;
    // SAFETY: reads the thread error set by the call above.
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        // SAFETY: we do not keep a handle to somebody else's mutex.
        unsafe {
            let _ = CloseHandle(handle);
        }
        return Some(Claim::Taken);
    }
    Some(Claim::Owner(InstanceGuard(handle)))
}
