//! RAII COM apartment for threads that talk to the shell.

use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};

/// Initialises an STA on the current thread; uninitialises on drop only if it succeeded.
pub struct ComGuard {
    initialised: bool,
}

impl ComGuard {
    pub fn new() -> Self {
        // SAFETY: balanced by CoUninitialize in Drop when the call succeeded.
        let hr = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        Self { initialised: hr.is_ok() }
    }
}

impl Default for ComGuard {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.initialised {
            // SAFETY: matches the successful CoInitializeEx in `new`.
            unsafe { CoUninitialize() };
        }
    }
}
