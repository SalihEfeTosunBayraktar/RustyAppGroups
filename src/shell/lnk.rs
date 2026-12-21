use std::path::Path;

use windows::core::{Interface, PCWSTR};
use windows::Win32::System::Com::{CoCreateInstance, IPersistFile, CLSCTX_INPROC_SERVER, STGM_READ};
use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};

const TEXT_CHARS: usize = 1024;

/// Fields of a `.lnk` file; empty strings when unset.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LnkInfo {
    pub target: String,
    pub args: String,
    pub description: String,
    pub icon_path: String,
    pub icon_index: i32,
    pub working_dir: String,
}

fn to_text(buf: &[u16]) -> String {
    let len = buf.iter().position(|c| *c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..len])
}

/// Reads a shortcut; COM must be initialised on the calling thread.
pub fn read_lnk(path: &Path) -> windows::core::Result<LnkInfo> {
    let wide: Vec<u16> = path.to_string_lossy().encode_utf16().chain(std::iter::once(0)).collect();
    // SAFETY: In-process shell link object used on this thread; every buffer is a live stack array.
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        link.cast::<IPersistFile>()?.Load(PCWSTR(wide.as_ptr()), STGM_READ)?;
        let mut info = LnkInfo::default();
        let mut buf = [0u16; TEXT_CHARS];
        if link.GetPath(&mut buf, std::ptr::null_mut(), 0).is_ok() {
            info.target = to_text(&buf);
        }
        buf.fill(0);
        if link.GetArguments(&mut buf).is_ok() {
            info.args = to_text(&buf);
        }
        buf.fill(0);
        if link.GetDescription(&mut buf).is_ok() {
            info.description = to_text(&buf);
        }
        buf.fill(0);
        if link.GetWorkingDirectory(&mut buf).is_ok() {
            info.working_dir = to_text(&buf);
        }
        buf.fill(0);
        let mut index = 0i32;
        if link.GetIconLocation(&mut buf, &mut index).is_ok() {
            info.icon_path = to_text(&buf);
            info.icon_index = index;
        }
        Ok(info)
    }
}

#[cfg(test)]
#[path = "lnk_tests.rs"]
mod lnk_tests;
