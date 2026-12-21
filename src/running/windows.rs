//! `EnumWindows` over visible, uncloaked, unowned, non-tool top-level windows.

use windows::core::PWSTR;
use windows::Win32::Foundation::{CloseHandle, BOOL, HWND, LPARAM};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows::Win32::System::Threading::{
    GetCurrentProcessId, OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetClassNameW, GetWindow, GetWindowLongPtrW, GetWindowTextW, GetWindowThreadProcessId, IsWindowVisible,
    GWL_EXSTYLE, GW_OWNER, WS_EX_TOOLWINDOW,
};

use super::{aumid, RunningApp};
use crate::config::PickerConfig;

const CLASS_CHARS: usize = 256;

struct Walk<'a> {
    cfg: &'a PickerConfig,
    out: Vec<(isize, RunningApp)>,
}

pub fn collect(cfg: &PickerConfig) -> Vec<RunningApp> {
    collect_windows(cfg).into_iter().map(|(_, app)| app).collect()
}

/// Every app window in z-order (topmost first) with its handle.
pub fn collect_windows(cfg: &PickerConfig) -> Vec<(isize, RunningApp)> {
    let mut walk = Walk { cfg, out: Vec::new() };
    // SAFETY: The callback only uses the `Walk` pointer, which outlives this synchronous call.
    unsafe {
        let _ = EnumWindows(Some(visit), LPARAM(&mut walk as *mut Walk as isize));
    }
    walk.out
}

unsafe extern "system" fn visit(hwnd: HWND, lparam: LPARAM) -> BOOL {
    // SAFETY: lparam is the `Walk` pointer from `collect`, valid for the whole enumeration.
    let walk = &mut *(lparam.0 as *mut Walk);
    if let Some(app) = describe(hwnd, walk.cfg) {
        walk.out.push((hwnd.0 as isize, app));
    }
    BOOL(1)
}

fn text_of(buf: &[u16], len: i32) -> String {
    String::from_utf16_lossy(&buf[..len.max(0) as usize]).trim().to_string()
}

/// Visible app window: no tool window, no owner, not cloaked, not ours, not a shell class.
unsafe fn is_app_window(hwnd: HWND, pid: u32, cfg: &PickerConfig) -> bool {
    let tool = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW.0 != 0;
    let owned = GetWindow(hwnd, GW_OWNER).is_ok_and(|o| !o.is_invalid());
    if !IsWindowVisible(hwnd).as_bool() || tool || owned || is_cloaked(hwnd) || pid == GetCurrentProcessId() {
        return false;
    }
    let mut buf = [0u16; CLASS_CHARS];
    let len = GetClassNameW(hwnd, &mut buf);
    let class = text_of(&buf, len);
    !cfg.skip_classes.iter().any(|c| c.eq_ignore_ascii_case(&class))
}

fn describe(hwnd: HWND, cfg: &PickerConfig) -> Option<RunningApp> {
    let mut pid = 0u32;
    // SAFETY: Plain Win32 queries on a window handle with live out-buffers.
    unsafe {
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if !is_app_window(hwnd, pid, cfg) {
            return None;
        }
        let mut buf = vec![0u16; cfg.title_chars];
        let len = GetWindowTextW(hwnd, &mut buf);
        let title = text_of(&buf, len);
        let (exe, process_aumid) = process_info(pid, cfg.path_chars)?;
        let frame_host = exe.to_lowercase().ends_with(&cfg.frame_host_exe.to_lowercase());
        let window_aumid = aumid::of_window(hwnd);
        let packaged = process_aumid.is_some() || frame_host;
        let aumid = process_aumid.or(window_aumid);
        if title.is_empty() || (frame_host && aumid.is_none()) {
            return None;
        }
        Some(RunningApp { title, exe, aumid, packaged })
    }
}

/// Exe path and package AUMID of process `pid`.
fn process_info(pid: u32, chars: usize) -> Option<(String, Option<String>)> {
    // SAFETY: The process handle is closed below; buffers are live for the calls.
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = vec![0u16; chars];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len).is_ok();
        let package = aumid::of_process(process);
        let _ = CloseHandle(process);
        let exe = String::from_utf16_lossy(&buf[..len as usize]);
        (ok && !exe.is_empty()).then_some((exe, package))
    }
}

unsafe fn is_cloaked(hwnd: HWND) -> bool {
    let mut cloaked = 0u32;
    let size = std::mem::size_of::<u32>() as u32;
    DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, &mut cloaked as *mut u32 as *mut _, size).is_ok() && cloaked != 0
}
