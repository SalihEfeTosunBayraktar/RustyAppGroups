//! Animation thread: moves the window per frame and asks it to repaint, stepped by `DwmFlush`.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Dwm::{DwmFlush, DwmGetCompositionTimingInfo, DWM_TIMING_INFO};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, SetWindowPos, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER};

use super::actions::{WM_POPUP_ANIM_DONE, WM_POPUP_FRAME};

const MS_PER_SECOND: f64 = 1000.0;

/// Display refresh interval in ms (`fallback_ms` when DWM cannot tell).
pub fn refresh_interval_ms(fallback_ms: u32) -> u32 {
    let mut info = DWM_TIMING_INFO { cbSize: std::mem::size_of::<DWM_TIMING_INFO>() as u32, ..Default::default() };
    // SAFETY: Sized out-struct; None queries the desktop composition timing.
    let ok = unsafe { DwmGetCompositionTimingInfo(None, &mut info) }.is_ok();
    let (num, den) = (info.rateRefresh.uiNumerator, info.rateRefresh.uiDenominator);
    if ok && num > 0 && den > 0 {
        ((MS_PER_SECOND * f64::from(den) / f64::from(num)).round() as u32).max(1)
    } else {
        fallback_ms
    }
}

pub struct AnimPlan {
    pub popup: isize,
    pub controller: isize,
    pub token: u64,
    /// One window position per frame (empty = no window movement).
    pub frames: Vec<(i32, i32)>,
    /// Keep posting repaint frames at least this long (content animation).
    pub min_duration: Duration,
    pub slide_out: bool,
    pub cancel: Arc<AtomicBool>,
}

fn frame(hwnd: HWND, pos: Option<&(i32, i32)>) {
    // SAFETY: Cross-thread positioning without z-order or activation change; the owner thread pumps messages.
    unsafe {
        if let Some(&(x, y)) = pos {
            let _ = SetWindowPos(hwnd, None, x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
        }
        let _ = PostMessageW(hwnd, WM_POPUP_FRAME, WPARAM(0), LPARAM(0));
        let t = Instant::now();
        // A flush that returns at once (no composition pending) must not spin the CPU
        if DwmFlush().is_err() || t.elapsed() < Duration::from_millis(1) {
            std::thread::sleep(Duration::from_millis(1));
        }
    }
}

/// Runs `plan` on its own thread; posts `WM_POPUP_ANIM_DONE` unless cancelled.
pub fn spawn(plan: AnimPlan) {
    std::thread::spawn(move || {
        let (hwnd, start) = (HWND(plan.popup as *mut _), Instant::now());
        let mut i = 0usize;
        while !plan.cancel.load(Ordering::Relaxed) && (i < plan.frames.len() || start.elapsed() < plan.min_duration) {
            frame(hwnd, plan.frames.get(i));
            i += 1;
        }
        if !plan.cancel.load(Ordering::Relaxed) {
            // SAFETY: Posting to our own controller window.
            unsafe {
                let _ = PostMessageW(HWND(plan.controller as *mut _), WM_POPUP_ANIM_DONE, WPARAM(plan.token as usize), LPARAM(isize::from(plan.slide_out)));
            }
        }
    });
}
