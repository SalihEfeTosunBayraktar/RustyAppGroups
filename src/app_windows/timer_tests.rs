//! Q27 reopen: an open form window must not starve the resident thread's timers (the taskbar peek
//! poll is a WM_TIMER). Uses a cloaked (never on screen), never-activated tool window.
//! Run with `cargo test --lib app_windows::timer_tests -- --ignored --nocapture`.

use std::time::{Duration, Instant};

use windows::Win32::Foundation::{BOOL, HWND};
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_CLOAK};
use windows::Win32::UI::WindowsAndMessaging::{
    DestroyWindow, DispatchMessageW, GetWindowLongPtrW, KillTimer, PeekMessageW, SetTimer, SetWindowLongPtrW, ShowWindow, TranslateMessage,
    GWL_EXSTYLE, MSG, PM_REMOVE, SW_SHOWNOACTIVATE, WM_PAINT, WM_TIMER, WS_EX_APPWINDOW, WS_EX_TOOLWINDOW,
};

use super::host::WindowsHost;
use super::host_tests::seed;
use crate::config::ConfigBundle;
use crate::import::test_util::{data_paths, TempDir};
use crate::shell::com::ComGuard;

const TIMER_MS: u32 = 50;
const RUN: Duration = Duration::from_millis(1000);

/// Shows `hwnd` cloaked (composed, never on screen), without a taskbar button or activation.
fn show_cloaked(hwnd: HWND) {
    // SAFETY: Our own window; cloaked and turned into a tool window before it is shown.
    unsafe {
        let cloak = BOOL::from(true);
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_CLOAK, std::ptr::from_ref(&cloak).cast(), std::mem::size_of::<BOOL>() as u32);
        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, (ex & !(WS_EX_APPWINDOW.0 as isize)) | WS_EX_TOOLWINDOW.0 as isize);
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
    }
}

/// Pumps the thread for `RUN` with a 50 ms thread timer; returns (timer ticks, paints).
fn count_timers_and_paints() -> (u32, u32) {
    let (mut ticks, mut paints) = (0, 0);
    let mut msg = MSG::default();
    // SAFETY: Thread timer and standard pump on this thread.
    unsafe {
        let id = SetTimer(None, 0, TIMER_MS, None);
        let end = Instant::now() + RUN;
        while Instant::now() < end {
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                match msg.message {
                    WM_TIMER => ticks += 1,
                    WM_PAINT => paints += 1,
                    _ => {}
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
                if Instant::now() >= end {
                    break;
                }
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        let _ = KillTimer(None, id);
    }
    (ticks, paints)
}

#[test]
#[ignore = "creates a cloaked window; run explicitly"]
fn open_main_window_does_not_starve_thread_timers() {
    let _com = ComGuard::new();
    let cfg = ConfigBundle::load_embedded().unwrap();
    std::env::set_var(&cfg.app.forms.hidden_env, "1");
    let dir = TempDir::new("timer-starve");
    seed(dir.path());
    let mut host = WindowsHost::new(cfg, data_paths(dir.path()));
    host.show_main();
    let hwnd = host.main.unwrap();
    show_cloaked(hwnd);
    let (ticks, paints) = count_timers_and_paints();
    // SAFETY: Our own window, destroyed on its thread.
    unsafe {
        let _ = DestroyWindow(hwnd);
    }
    println!("with the main window open for {RUN:?}: {ticks} timer ticks (50 ms), {paints} WM_PAINT");
    let expected = (RUN.as_millis() as u32 / TIMER_MS) / 2;
    assert!(ticks >= expected, "timer starved: {ticks} ticks, {paints} paints");
    assert!(paints < 20, "the window keeps repainting itself: {paints} paints in {RUN:?}");
}
