//! Read-only registry access for `facts`.

use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::{RegCloseKey, RegEnumKeyExW, RegEnumValueW, RegGetValueW, RegOpenKeyExW, HKEY, KEY_READ, RRF_RT_REG_SZ};

const TEXT_UNITS: usize = 2048;

pub fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

pub struct Key(HKEY);

impl Key {
    pub fn open(root: HKEY, path: &str) -> Option<Self> {
        let (path, mut key) = (wide(path), HKEY::default());
        // SAFETY: NUL-terminated path and a live out-handle, closed on drop.
        let status = unsafe { RegOpenKeyExW(root, PCWSTR(path.as_ptr()), 0, KEY_READ, &mut key) };
        (status == ERROR_SUCCESS).then_some(Self(key))
    }

    /// Names of the sub-keys (`values` false) or values (true).
    pub fn names(&self, values: bool) -> Vec<String> {
        let mut out = Vec::new();
        for index in 0.. {
            let mut name = [0u16; TEXT_UNITS];
            let mut len = name.len() as u32;
            // SAFETY: A live buffer of the length passed.
            let status = unsafe {
                if values {
                    RegEnumValueW(self.0, index, PWSTR(name.as_mut_ptr()), &mut len, None, None, None, None)
                } else {
                    RegEnumKeyExW(self.0, index, PWSTR(name.as_mut_ptr()), &mut len, None, PWSTR::null(), None, None)
                }
            };
            if status != ERROR_SUCCESS {
                break;
            }
            out.push(String::from_utf16_lossy(&name[..len as usize]));
        }
        out
    }

    /// A string value (`""`: the default value), environment variables expanded.
    pub fn text(&self, name: &str) -> Option<String> {
        let name = wide(name);
        let mut buf = [0u16; TEXT_UNITS];
        let mut bytes = std::mem::size_of_val(&buf) as u32;
        // SAFETY: Live buffer and size.
        let status = unsafe {
            RegGetValueW(self.0, PCWSTR::null(), PCWSTR(name.as_ptr()), RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr().cast()), Some(&mut bytes))
        };
        let units = (bytes as usize / 2).saturating_sub(1).min(buf.len());
        (status == ERROR_SUCCESS).then(|| String::from_utf16_lossy(&buf[..units]))
    }
}

impl Drop for Key {
    fn drop(&mut self) {
        // SAFETY: A key opened by `open`, closed once.
        unsafe {
            let _ = RegCloseKey(self.0);
        }
    }
}
