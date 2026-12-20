//! Tray icon handles: group `.ico` files, the embedded app icon, or a stock fallback.

use windows::core::PCWSTR;
use windows::Win32::Foundation::HINSTANCE;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    DestroyIcon, GetSystemMetrics, LoadIconW, LoadImageW, HICON, IDI_APPLICATION, IMAGE_ICON, LR_DEFAULTCOLOR,
    LR_LOADFROMFILE, SM_CXSMICON,
};

/// An icon the tray owns (destroyed on drop) or a shared stock icon (left alone).
pub struct OwnedIcon {
    pub handle: HICON,
    owned: bool,
}

impl Drop for OwnedIcon {
    fn drop(&mut self) {
        if self.owned {
            // SAFETY: handle came from LoadImageW and is destroyed once.
            unsafe {
                let _ = DestroyIcon(self.handle);
            }
        }
    }
}

fn small_icon_px() -> i32 {
    // SAFETY: plain metric query.
    unsafe { GetSystemMetrics(SM_CXSMICON) }
}

fn stock() -> OwnedIcon {
    // SAFETY: loads the shared application icon; it must not be destroyed.
    let handle = unsafe { LoadIconW(None, IDI_APPLICATION) }.unwrap_or_default();
    OwnedIcon { handle, owned: false }
}

fn from_file(path: &str) -> Option<OwnedIcon> {
    let wide: Vec<u16> = path.encode_utf16().chain([0]).collect();
    let px = small_icon_px();
    // SAFETY: `wide` is NUL-terminated and outlives the call.
    let handle = unsafe { LoadImageW(None, PCWSTR(wide.as_ptr()), IMAGE_ICON, px, px, LR_LOADFROMFILE) }.ok()?;
    Some(OwnedIcon { handle: HICON(handle.0), owned: true })
}

fn from_resource(resource_id: u16) -> Option<OwnedIcon> {
    let px = small_icon_px();
    // SAFETY: MAKEINTRESOURCE-style id against our own module.
    let module = unsafe { GetModuleHandleW(None) }.ok()?;
    let handle = unsafe {
        LoadImageW(HINSTANCE(module.0), PCWSTR(usize::from(resource_id) as *const u16), IMAGE_ICON, px, px, LR_DEFAULTCOLOR)
    }
    .ok()?;
    Some(OwnedIcon { handle: HICON(handle.0), owned: true })
}

/// Group icon file, else the stock icon.
pub fn load_group_icon(path: Option<&str>) -> OwnedIcon {
    path.and_then(from_file).unwrap_or_else(stock)
}

/// The exe's embedded icon, else the stock icon.
pub fn load_app_icon(resource_id: u16) -> OwnedIcon {
    from_resource(resource_id).unwrap_or_else(stock)
}
