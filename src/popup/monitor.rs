//! Builds `MonitorGeo` for a screen point from Win32.

use windows::Win32::Foundation::{LPARAM, RECT};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITORINFO};
use windows::Win32::UI::Shell::{SHAppBarMessage, ABE_LEFT, ABE_RIGHT, ABE_TOP, ABM_GETSTATE, ABM_GETTASKBARPOS, ABS_AUTOHIDE, APPBARDATA};

use super::placement::{Edge, IRect, MonitorGeo};
use crate::ui_common::dpi::{monitor_at, monitor_dpi, scale_of};

fn irect(r: RECT) -> IRect {
    IRect { left: r.left, top: r.top, right: r.right, bottom: r.bottom }
}

fn appbar() -> APPBARDATA {
    APPBARDATA { cbSize: std::mem::size_of::<APPBARDATA>() as u32, lParam: LPARAM(0), ..Default::default() }
}

fn auto_hide() -> bool {
    let mut data = appbar();
    // SAFETY: Valid APPBARDATA with cbSize set.
    let state = unsafe { SHAppBarMessage(ABM_GETSTATE, &mut data) };
    (state as u32 & ABS_AUTOHIDE) != 0
}

fn appbar_edge() -> Edge {
    let mut data = appbar();
    // SAFETY: Valid APPBARDATA with cbSize set.
    if unsafe { SHAppBarMessage(ABM_GETTASKBARPOS, &mut data) } == 0 {
        return Edge::Bottom;
    }
    match data.uEdge {
        e if e == ABE_TOP => Edge::Top,
        e if e == ABE_LEFT => Edge::Left,
        e if e == ABE_RIGHT => Edge::Right,
        _ => Edge::Bottom,
    }
}

/// Geometry of the monitor nearest to (x, y).
pub fn geo_at(x: i32, y: i32) -> MonitorGeo {
    let monitor = monitor_at(x, y);
    let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
    // SAFETY: Valid monitor handle and sized MONITORINFO.
    unsafe {
        let _ = GetMonitorInfoW(monitor, &mut info);
    }
    let (full, work) = (irect(info.rcMonitor), irect(info.rcWork));
    let edge = if full == work { appbar_edge() } else { Edge::Bottom };
    MonitorGeo { monitor: full, work, scale: scale_of(monitor_dpi(monitor)), auto_hide: auto_hide(), appbar_edge: edge }
}
