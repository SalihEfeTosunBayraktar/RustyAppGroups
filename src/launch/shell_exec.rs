//! Thin `ShellExecuteExW` wrapper.

use windows::core::PCWSTR;
use windows::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

use super::error::{win32_code, LaunchError};
use crate::shell::com::ComGuard;

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

/// Runs `verb` on `file`. Empty `args`/`dir` are passed as null.
pub fn execute(verb: &str, file: &str, args: &str, dir: Option<&str>) -> Result<(), LaunchError> {
    if file.trim().is_empty() {
        return Err(LaunchError::EmptyPath);
    }
    let _com = ComGuard::new();
    let (verb_w, file_w, args_w) = (wide(verb), wide(file), wide(args));
    let dir_w = dir.map(wide);
    let mut info = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_FLAG_NO_UI | SEE_MASK_NOASYNC,
        lpVerb: PCWSTR(verb_w.as_ptr()),
        lpFile: PCWSTR(file_w.as_ptr()),
        lpParameters: if args.is_empty() { PCWSTR::null() } else { PCWSTR(args_w.as_ptr()) },
        lpDirectory: dir_w.as_ref().map_or(PCWSTR::null(), |d| PCWSTR(d.as_ptr())),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    // SAFETY: every pointer in `info` refers to a buffer that outlives the call.
    unsafe { ShellExecuteExW(&mut info) }
        .map_err(|e| LaunchError::ShellExecute { path: file.to_string(), code: win32_code(e.code().0) })
}
