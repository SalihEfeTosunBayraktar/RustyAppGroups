//! DWM live thumbnails (registered only while the preview is visible) and bringing a window to front.

use windows::Win32::Foundation::{BOOL, HWND, RECT};
use windows::Win32::Graphics::Dwm::{
    DwmQueryThumbnailSourceSize, DwmRegisterThumbnail, DwmUnregisterThumbnail, DwmUpdateThumbnailProperties,
    DWM_THUMBNAIL_PROPERTIES, DWM_TNP_OPACITY, DWM_TNP_RECTDESTINATION, DWM_TNP_SOURCECLIENTAREAONLY, DWM_TNP_VISIBLE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetWindowPlacement, IsIconic, IsWindow, SetForegroundWindow, ShowWindow, SW_RESTORE, WINDOWPLACEMENT,
};

use crate::ui_common::RectF;

const OPAQUE: u8 = 255;

/// One registered thumbnail; unregistered on drop.
pub struct Thumb {
    id: isize,
    pub source: HWND,
    pub title: String,
}

impl Thumb {
    /// Registers `source` to be drawn into `dest`; `None` when DWM refuses (window gone, elevated, ...).
    pub fn register(dest: HWND, source: isize, title: String) -> Option<Self> {
        let source = HWND(source as *mut _);
        // SAFETY: Both handles are plain window handles; DWM validates them.
        let id = unsafe { IsWindow(source).as_bool().then(|| DwmRegisterThumbnail(dest, source).ok()).flatten()? };
        Some(Self { id, source, title })
    }

    /// Source size in pixels; a minimized window reports its restored size.
    pub fn source_size(&self) -> (f32, f32) {
        // SAFETY: Live thumbnail id and window handle; sized out-structs.
        unsafe {
            if IsIconic(self.source).as_bool() {
                let mut wp = WINDOWPLACEMENT { length: std::mem::size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
                if GetWindowPlacement(self.source, &mut wp).is_ok() {
                    let r = wp.rcNormalPosition;
                    return ((r.right - r.left) as f32, (r.bottom - r.top) as f32);
                }
            }
            DwmQueryThumbnailSourceSize(self.id).map_or((0.0, 0.0), |s| (s.cx as f32, s.cy as f32))
        }
    }

    /// Shows the thumbnail in `dest` (DIPs) of the destination window at `scale`.
    pub fn show_at(&self, dest: RectF, scale: f32) {
        let px = |v: f32| (v * scale).round() as i32;
        let props = DWM_THUMBNAIL_PROPERTIES {
            dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_VISIBLE | DWM_TNP_OPACITY | DWM_TNP_SOURCECLIENTAREAONLY,
            rcDestination: RECT { left: px(dest.left), top: px(dest.top), right: px(dest.right), bottom: px(dest.bottom) },
            opacity: OPAQUE,
            fVisible: BOOL::from(true),
            fSourceClientAreaOnly: BOOL::from(false),
            ..Default::default()
        };
        // SAFETY: Live thumbnail id and a stack struct.
        unsafe {
            let _ = DwmUpdateThumbnailProperties(self.id, &props);
        }
    }
}

impl Drop for Thumb {
    fn drop(&mut self) {
        // SAFETY: Our own registration.
        unsafe {
            let _ = DwmUnregisterThumbnail(self.id);
        }
    }
}

/// Restores `hwnd` if minimized and makes it the foreground window.
pub fn bring_to_front(hwnd: HWND) {
    // SAFETY: Plain window calls; our process owns the foreground (the popup is active), so the switch is allowed.
    unsafe {
        if IsIconic(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_RESTORE);
        }
        let _ = SetForegroundWindow(hwnd);
    }
}
