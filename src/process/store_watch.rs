//! Tells the resident that files in the data folder changed, so shortcut keys follow edits made
//! outside its own windows. The thread sleeps in the kernel until a change; nothing is polled.

use std::path::Path;

use windows::core::PCWSTR;
use windows::Win32::Foundation::{HWND, LPARAM, WAIT_OBJECT_0, WPARAM};
use windows::Win32::Storage::FileSystem::{
    FindFirstChangeNotificationW, FindNextChangeNotification, FILE_NOTIFY_CHANGE_FILE_NAME, FILE_NOTIFY_CHANGE_LAST_WRITE,
};
use windows::Win32::System::Threading::{WaitForSingleObject, INFINITE};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

use super::ipc::wide;

/// Posted to the resident window after a change.
pub const WM_STORE_CHANGED: u32 = WM_APP + 0x70;

/// Starts the watcher of `dir`; it ends with the process.
pub fn watch(dir: &Path, controller: HWND) -> bool {
    let path = wide(&dir.to_string_lossy());
    let filter = FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_LAST_WRITE;
    // SAFETY: NUL-terminated path that outlives the call.
    let Ok(handle) = (unsafe { FindFirstChangeNotificationW(PCWSTR(path.as_ptr()), false, filter) }) else { return false };
    let (handle, hwnd) = (handle.0 as isize, controller.0 as isize);
    let spawned = std::thread::Builder::new().name("store-watch".into()).spawn(move || {
        let handle = windows::Win32::Foundation::HANDLE(handle as *mut _);
        // SAFETY: The notification handle is owned by this thread alone.
        unsafe {
            while WaitForSingleObject(handle, INFINITE) == WAIT_OBJECT_0 {
                let _ = PostMessageW(HWND(hwnd as *mut _), WM_STORE_CHANGED, WPARAM(0), LPARAM(0));
                if FindNextChangeNotification(handle).is_err() {
                    break;
                }
            }
        }
    });
    spawned.is_ok()
}
