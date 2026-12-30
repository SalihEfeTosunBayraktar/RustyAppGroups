//! Windows facts for the report: version, local time, displays, the Downloads folder.

use std::path::PathBuf;

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{BOOL, LPARAM, RECT, TRUE};
use windows::Win32::Graphics::Gdi::{EnumDisplayMonitors, HDC, HMONITOR};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RRF_RT_REG_SZ};
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::UI::Shell::{FOLDERID_Downloads, IsUserAnAdmin, SHGetKnownFolderPath, KF_FLAG_DEFAULT};

use crate::popup::monitor::geo_at;

const VERSION_KEY: PCWSTR = w!("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion");
const UNKNOWN: &str = "?";

#[derive(Debug, Clone, Copy)]
pub(super) struct LocalTime {
    date: [u16; 3],
    time: [u16; 4],
}

impl LocalTime {
    pub(super) fn clock(&self) -> String {
        let [h, m, s, ms] = self.time;
        format!("{h:02}:{m:02}:{s:02}.{ms:03}")
    }

    pub(super) fn date(&self) -> String {
        let [y, m, d] = self.date;
        format!("{y}-{m:02}-{d:02}")
    }

    /// For file names: `2026-12-31_010512`.
    pub(super) fn stamp(&self) -> String {
        let [h, m, s, _] = self.time;
        format!("{}_{h:02}{m:02}{s:02}", self.date())
    }
}

pub(super) fn local_time() -> LocalTime {
    // SAFETY: Plain clock query.
    let t = unsafe { GetLocalTime() };
    LocalTime { date: [t.wYear, t.wMonth, t.wDay], time: [t.wHour, t.wMinute, t.wSecond, t.wMilliseconds] }
}

/// For example `25H2, build 26300.1234`.
pub(super) fn windows_version() -> String {
    let text = |name| read_text(name).unwrap_or_else(|| UNKNOWN.to_string());
    let revision = read_number(w!("UBR")).map_or_else(|| UNKNOWN.to_string(), |n| n.to_string());
    format!("{}, build {}.{revision}", text(w!("DisplayVersion")), text(w!("CurrentBuildNumber")))
}

fn read_text(name: PCWSTR) -> Option<String> {
    let mut buffer = [0u16; 64];
    let mut size = std::mem::size_of_val(&buffer) as u32;
    // SAFETY: Static NUL-terminated names; the buffer and its byte size belong together.
    let status = unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, VERSION_KEY, name, RRF_RT_REG_SZ, None, Some(buffer.as_mut_ptr().cast()), Some(&mut size)) };
    let len = buffer.iter().position(|u| *u == 0)?;
    status.is_ok().then(|| String::from_utf16_lossy(&buffer[..len]))
}

fn read_number(name: PCWSTR) -> Option<u32> {
    let mut value = 0u32;
    let mut size = std::mem::size_of::<u32>() as u32;
    // SAFETY: Static NUL-terminated names; the output is exactly one DWORD.
    let status = unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, VERSION_KEY, name, RRF_RT_REG_DWORD, None, Some(std::ptr::from_mut(&mut value).cast()), Some(&mut size)) };
    status.is_ok().then_some(value)
}

/// Explorer cannot drop files on a window of an elevated process.
pub(super) fn is_admin() -> bool {
    // SAFETY: Plain token query.
    unsafe { IsUserAnAdmin() }.as_bool()
}

unsafe extern "system" fn collect(_: HMONITOR, _: HDC, rect: *mut RECT, out: LPARAM) -> BOOL {
    // SAFETY: `out` is the Vec passed by `displays` below, alive for the whole enumeration.
    unsafe { (*(out.0 as *mut Vec<RECT>)).push(*rect) };
    TRUE
}

/// One line per display: size, position, scale and what the taskbar leaves free.
pub(super) fn displays() -> Vec<String> {
    let mut rects: Vec<RECT> = Vec::new();
    // SAFETY: The callback only runs during this call.
    let _ = unsafe { EnumDisplayMonitors(None, None, Some(collect), LPARAM(std::ptr::from_mut(&mut rects) as isize)) };
    rects
        .iter()
        .map(|r| {
            let geo = geo_at((r.left + r.right) / 2, (r.top + r.bottom) / 2);
            let (m, w) = (geo.monitor, geo.work);
            format!(
                "{}x{} at {},{} | scale {:.0}% | work area {}x{} at {},{} | taskbar auto-hide {}, edge {:?}",
                m.right - m.left, m.bottom - m.top, m.left, m.top, geo.scale * 100.0, w.right - w.left, w.bottom - w.top, w.left, w.top, geo.auto_hide, geo.appbar_edge,
            )
        })
        .collect()
}

/// The user's Downloads folder, where the file is easy to find and attach.
pub fn downloads_dir() -> Option<PathBuf> {
    // SAFETY: The returned string is copied, then freed as the API requires.
    unsafe {
        let raw = SHGetKnownFolderPath(&FOLDERID_Downloads, KF_FLAG_DEFAULT, None).ok()?;
        let path = raw.to_string().ok().map(PathBuf::from);
        CoTaskMemFree(Some(raw.0.cast()));
        path
    }
}
