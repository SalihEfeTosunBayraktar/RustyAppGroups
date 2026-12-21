use windows::Win32::Foundation::POINT;
use windows::Win32::Graphics::Gdi::{MonitorFromPoint, HMONITOR, MONITOR_DEFAULTTONEAREST};
use windows::Win32::UI::HiDpi::{
    GetDpiForMonitor, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, MDT_EFFECTIVE_DPI,
};

pub const BASE_DPI: f32 = 96.0;

/// Makes the process per-monitor-v2 DPI aware; call before any coordinate query.
pub fn enable_per_monitor_v2() {
    // SAFETY: Process-wide setting; fails harmlessly when already set (e.g. by a manifest).
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
}

pub fn monitor_at(x: i32, y: i32) -> HMONITOR {
    // SAFETY: Plain monitor lookup.
    unsafe { MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST) }
}

/// Effective DPI of a monitor (96 when unknown).
pub fn monitor_dpi(monitor: HMONITOR) -> f32 {
    let (mut x, mut y) = (0u32, 0u32);
    // SAFETY: Out-pointers are valid stack locals.
    match unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut x, &mut y) } {
        Ok(()) if x > 0 => x as f32,
        _ => BASE_DPI,
    }
}

pub fn scale_of(dpi: f32) -> f32 {
    dpi / BASE_DPI
}

pub fn dip_to_px(dip: f32, scale: f32) -> i32 {
    (dip * scale).round() as i32
}
