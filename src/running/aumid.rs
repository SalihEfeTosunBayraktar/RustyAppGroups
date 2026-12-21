//! AppUserModelIDs of windows and packaged processes.

use windows::core::PWSTR;
use windows::Win32::Foundation::{ERROR_SUCCESS, HANDLE, HWND};
use windows::Win32::Storage::EnhancedStorage::PKEY_AppUserModel_ID;
use windows::Win32::Storage::Packaging::Appx::{GetApplicationUserModelId, APPLICATION_USER_MODEL_ID_MAX_LENGTH};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::System::Com::StructuredStorage::PropVariantToStringAlloc;
use windows::Win32::UI::Shell::PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow};

/// The AUMID set on a window (UWP frames, Squirrel and other apps that set one).
pub fn of_window(hwnd: HWND) -> Option<String> {
    // SAFETY: Property store of a live window; the string is freed with CoTaskMemFree.
    unsafe {
        let store: IPropertyStore = SHGetPropertyStoreForWindow(hwnd).ok()?;
        let value = store.GetValue(&PKEY_AppUserModel_ID).ok()?;
        let text = PropVariantToStringAlloc(&value).ok()?;
        let out = text.to_string().ok();
        CoTaskMemFree(Some(text.0 as *const _));
        out.filter(|s| !s.trim().is_empty())
    }
}

/// The AUMID of a packaged process; `None` for classic desktop apps.
pub fn of_process(process: HANDLE) -> Option<String> {
    let mut buf = [0u16; APPLICATION_USER_MODEL_ID_MAX_LENGTH as usize + 1];
    let mut len = buf.len() as u32;
    // SAFETY: `buf` is a live buffer of `len` characters.
    let rc = unsafe { GetApplicationUserModelId(process, &mut len, PWSTR(buf.as_mut_ptr())) };
    let end = buf.iter().position(|c| *c == 0).unwrap_or(buf.len());
    (rc == ERROR_SUCCESS && end > 0).then(|| String::from_utf16_lossy(&buf[..end]))
}
