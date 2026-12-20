use thiserror::Error;

/// Why an item could not be launched.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum LaunchError {
    #[error("failed to launch {path}: Windows error {code}")]
    ShellExecute { path: String, code: u32 },
    #[error("nothing to launch: path is empty")]
    EmptyPath,
}

impl LaunchError {
    pub fn code(&self) -> Option<u32> {
        match self {
            LaunchError::ShellExecute { code, .. } => Some(*code),
            LaunchError::EmptyPath => None,
        }
    }
}

/// Extracts the Win32 code from an `HRESULT_FROM_WIN32` value (0x8007xxxx).
pub fn win32_code(hresult: i32) -> u32 {
    let bits = hresult as u32;
    if bits >> 16 == 0x8007 { bits & 0xFFFF } else { bits }
}
