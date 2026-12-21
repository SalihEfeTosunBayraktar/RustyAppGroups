//! Off-UI-thread lookup of an item's open windows; the result is posted back to the preview window.

use std::sync::mpsc::Sender;

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

use super::matching::{select, Found};
use super::target;
use crate::config::PickerConfig;
use crate::running;
use crate::shell::com::ComGuard;
use crate::shell::lnk::read_lnk;

/// To the preview window: a lookup finished (wparam = generation).
pub const WM_PREVIEW_READY: u32 = WM_APP + 0x50;

pub struct Lookup {
    pub generation: u64,
    pub windows: Vec<Found>,
}

/// Starts the lookup for item `path`; only the newest generation is used by the receiver.
pub fn spawn(path: String, generation: u64, picker: PickerConfig, max: usize, preview: isize, tx: Sender<Lookup>) {
    std::thread::spawn(move || {
        crate::trace::mark("preview.lookup_start");
        let _com = ComGuard::new();
        let target = target::of_path(&path, |p| read_lnk(p).ok());
        let windows = if target.is_empty() { Vec::new() } else { select(&target, &running::app_windows(&picker), max) };
        if tx.send(Lookup { generation, windows }).is_ok() {
            // SAFETY: Posting to the preview window; a closed window just drops the message.
            unsafe {
                let _ = PostMessageW(HWND(preview as *mut _), WM_PREVIEW_READY, WPARAM(generation as usize), LPARAM(0));
            }
        }
        crate::trace::mark("preview.lookup_done");
    });
}
