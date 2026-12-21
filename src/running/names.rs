//! Friendly app names: what Start shows for an AUMID, or the exe's FileDescription.

use std::path::Path;

use windows::core::{w, PCWSTR};
use windows::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::{ILFree, SHGetNameFromIDList, SHParseDisplayName, SIGDN_NORMALDISPLAY};

use super::{RunningApp, APPS_FOLDER};

/// The display name of an AppsFolder item (`Get-StartApps` name); `None` when it is not registered.
pub fn of_aumid(aumid: &str) -> Option<String> {
    let wide: Vec<u16> = format!("{APPS_FOLDER}{aumid}").encode_utf16().chain(std::iter::once(0)).collect();
    let mut pidl: *mut ITEMIDLIST = std::ptr::null_mut();
    // SAFETY: `wide` is NUL-terminated; the PIDL and the returned string are freed below.
    unsafe {
        SHParseDisplayName(PCWSTR(wide.as_ptr()), None, &mut pidl, 0, None).ok()?;
        let name = SHGetNameFromIDList(pidl, SIGDN_NORMALDISPLAY);
        ILFree(Some(pidl));
        let name = name.ok()?;
        let text = name.to_string().ok();
        CoTaskMemFree(Some(name.0 as *const _));
        text.map(|t| t.trim().to_string()).filter(|t| !t.is_empty() && !t.eq_ignore_ascii_case(aumid))
    }
}

/// The `FileDescription` of an exe's version resource.
pub fn file_description(exe: &Path) -> Option<String> {
    let wide: Vec<u16> = exe.to_string_lossy().encode_utf16().chain(std::iter::once(0)).collect();
    // SAFETY: Buffers outlive the calls; the version block is only read inside this function.
    unsafe {
        let size = GetFileVersionInfoSizeW(PCWSTR(wide.as_ptr()), None);
        if size == 0 {
            return None;
        }
        let mut block = vec![0u8; size as usize];
        GetFileVersionInfoW(PCWSTR(wide.as_ptr()), 0, size, block.as_mut_ptr() as *mut _).ok()?;
        let (mut ptr, mut len) = (std::ptr::null_mut(), 0u32);
        if !VerQueryValueW(block.as_ptr() as *const _, w!("\\VarFileInfo\\Translation"), &mut ptr, &mut len).as_bool() || len < 4 {
            return None;
        }
        let lang = std::slice::from_raw_parts(ptr as *const u16, 2);
        let query: Vec<u16> = format!("\\StringFileInfo\\{:04x}{:04x}\\FileDescription", lang[0], lang[1]).encode_utf16().chain(std::iter::once(0)).collect();
        if !VerQueryValueW(block.as_ptr() as *const _, PCWSTR(query.as_ptr()), &mut ptr, &mut len).as_bool() || len == 0 {
            return None;
        }
        let text = String::from_utf16_lossy(std::slice::from_raw_parts(ptr as *const u16, len as usize));
        Some(text.trim_end_matches('\0').trim().to_string()).filter(|t| !t.is_empty())
    }
}

/// The name Start would show for `app`, or its window title when nothing better is found.
pub fn friendly(app: &RunningApp) -> String {
    let by_aumid = app.aumid.as_deref().and_then(of_aumid);
    let found = if app.packaged { by_aumid } else { by_aumid.or_else(|| file_description(Path::new(&app.exe))) };
    found.unwrap_or_else(|| app.title.clone())
}
