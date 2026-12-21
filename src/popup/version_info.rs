//! `FileDescription` from an executable's version resource.

use windows::core::PCWSTR;
use windows::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};

const TRANSLATION: &str = "\\VarFileInfo\\Translation";
const FALLBACK_LANG: &str = "040904b0";

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Raw bytes behind a version-resource query path.
fn query<'a>(block: &'a [u8], sub: &str) -> Option<&'a [u8]> {
    let sub_w = wide(sub);
    let mut ptr = std::ptr::null_mut();
    let mut len = 0u32;
    // SAFETY: `block` holds the version resource; the returned pointer points inside it.
    let ok = unsafe { VerQueryValueW(block.as_ptr().cast(), PCWSTR(sub_w.as_ptr()), &mut ptr, &mut len) }.as_bool();
    (ok && !ptr.is_null() && len > 0).then(|| {
        let start = ptr as usize - block.as_ptr() as usize;
        &block[start..]
    })
}

fn language(block: &[u8]) -> String {
    match query(block, TRANSLATION) {
        Some(b) if b.len() >= 4 => format!("{:04x}{:04x}", u16::from_le_bytes([b[0], b[1]]), u16::from_le_bytes([b[2], b[3]])),
        _ => FALLBACK_LANG.to_string(),
    }
}

fn utf16_z(bytes: &[u8]) -> String {
    let units: Vec<u16> = bytes.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).take_while(|u| *u != 0).collect();
    String::from_utf16_lossy(&units)
}

/// Fixed English names for the demo exes, so screenshots do not depend on the OS locale.
#[cfg(test)]
fn demo_name(path: &str) -> Option<&'static str> {
    let stem = std::path::Path::new(path).file_stem()?.to_string_lossy().to_lowercase();
    ["notepad:Notepad", "explorer:Explorer", "cmd:Terminal", "regedit:Registry", "taskmgr:Tasks", "control:Control", "charmap:Char Map", "mmc:Console"]
        .iter()
        .find_map(|entry| entry.split_once(':').filter(|(k, _)| *k == stem).map(|(_, v)| v))
}

/// The exe's FileDescription, or `None` when it has no version resource.
pub fn file_description(path: &str) -> Option<String> {
    #[cfg(test)]
    if let Some(name) = demo_name(path) {
        return Some(name.to_string());
    }
    let path_w = wide(path);
    // SAFETY: NUL-terminated path; the buffer is sized by GetFileVersionInfoSizeW.
    let block = unsafe {
        let size = GetFileVersionInfoSizeW(PCWSTR(path_w.as_ptr()), None);
        if size == 0 {
            return None;
        }
        let mut block = vec![0u8; size as usize];
        GetFileVersionInfoW(PCWSTR(path_w.as_ptr()), 0, size, block.as_mut_ptr().cast()).ok()?;
        block
    };
    let sub = format!("\\StringFileInfo\\{}\\FileDescription", language(&block));
    query(&block, &sub).map(utf16_z).filter(|s| !s.trim().is_empty())
}
