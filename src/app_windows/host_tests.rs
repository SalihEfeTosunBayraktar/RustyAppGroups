//! Live smoke test with hidden (never shown) form windows, plus a working-set probe.
//! Run with `cargo test --lib app_windows -- --ignored --nocapture`.

use std::path::Path;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::ProcessStatus::{EmptyWorkingSet, GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX};
use windows::Win32::System::Threading::GetCurrentProcess;
use windows::Win32::UI::WindowsAndMessaging::{DestroyWindow, DispatchMessageW, IsWindowVisible, PeekMessageW, SendMessageW, TranslateMessage, MSG, PM_REMOVE, WM_PAINT};

use super::host::{alive, WindowsHost};
use crate::config::ConfigBundle;
use crate::group_ops::{save_group, GroupDraft, IconChoice, OpsContext};
use crate::icons::IconService;
use crate::import::test_util::{data_paths, TempDir};
use crate::model::{Group, PathData};
use crate::shell::com::ComGuard;

const EXES: [&str; 4] = [r"C:\Windows\System32\notepad.exe", r"C:\Windows\explorer.exe", r"C:\Windows\System32\cmd.exe", r"C:\Windows\regedit.exe"];
const PUMP: Duration = Duration::from_millis(600);
const MB: f64 = 1024.0 * 1024.0;
const CYCLES: usize = 5;
/// Allowed private-bytes drift across the later cycles (allocator and shell caches).
const GROWTH_MB: f64 = 3.0;

pub(super) fn pump(for_: Duration) {
    let end = Instant::now() + for_;
    let mut msg = MSG::default();
    // SAFETY: Standard message pump on this thread.
    unsafe {
        while Instant::now() < end {
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

/// (working set, private bytes) in MB.
pub(super) fn memory() -> (f64, f64) {
    let mut c = PROCESS_MEMORY_COUNTERS_EX::default();
    // SAFETY: The counters struct is sized for the EX variant.
    unsafe {
        let _ = GetProcessMemoryInfo(GetCurrentProcess(), &mut c as *mut _ as *mut PROCESS_MEMORY_COUNTERS, std::mem::size_of_val(&c) as u32);
    }
    (c.WorkingSetSize as f64 / MB, c.PrivateUsage as f64 / MB)
}

pub(super) fn trimmed() -> (f64, f64) {
    // SAFETY: Pseudo handle of this process.
    unsafe {
        let _ = EmptyWorkingSet(GetCurrentProcess());
    }
    memory()
}

pub(super) fn seed(root: &Path) {
    let cfg = ConfigBundle::load_embedded().unwrap();
    let ctx = OpsContext::isolated(data_paths(root), std::env::current_exe().unwrap(), " - Copy");
    let icons = IconService::new(cfg.app.icons.clone(), ctx.paths.clone()).unwrap();
    let mut g = Group::named("Smoke");
    EXES.iter().for_each(|e| drop(g.path.insert(e.to_string(), PathData::default())));
    save_group(&ctx, &icons, &GroupDraft { group: g, icon: IconChoice::Grid(2), ..GroupDraft::default() }).unwrap();
}

fn open_all(host: &mut WindowsHost) -> Vec<HWND> {
    host.show_main();
    host.show_editor(Some("1"));
    host.show_editor(None);
    host.show_settings();
    let mut windows: Vec<HWND> = host.main.into_iter().chain(host.settings_window).collect();
    windows.extend(host.editors.iter().map(|(_, h)| *h));
    windows
}

/// Opens, paints and closes every window; returns memory while open and after closing + trim.
fn cycle(host: &mut WindowsHost) -> ((f64, f64), (f64, f64)) {
    let windows = open_all(host);
    assert_eq!(windows.len(), 4);
    pump(PUMP);
    for hwnd in &windows {
        // SAFETY: Our own live, hidden windows.
        unsafe {
            assert!(!IsWindowVisible(*hwnd).as_bool());
            SendMessageW(*hwnd, WM_PAINT, WPARAM(0), LPARAM(0));
        }
    }
    let open = memory();
    // SAFETY: Our own windows, destroyed on their thread.
    windows.iter().for_each(|h| unsafe { drop(DestroyWindow(*h)) });
    pump(PUMP);
    assert!(windows.iter().all(|h| !alive(*h)) && !host.any_open());
    (open, trimmed())
}

#[test]
#[ignore = "creates hidden windows; run explicitly"]
fn hidden_windows_open_paint_close_and_memory_returns() {
    let _com = ComGuard::new();
    let cfg = ConfigBundle::load_embedded().unwrap();
    std::env::set_var(&cfg.app.forms.hidden_env, "1");
    let dir = TempDir::new("host-smoke");
    seed(dir.path());
    let mut host = WindowsHost::new(cfg, data_paths(dir.path()));
    assert!(!host.visible);
    pump(PUMP);
    let idle = trimmed();
    let (open, first) = cycle(&mut host);
    let later: Vec<(f64, f64)> = (0..CYCLES).map(|_| cycle(&mut host).1).collect();
    let second = later[0];
    let last = later[later.len() - 1];
    println!("private MB after each later cycle: {:.1?}", later.iter().map(|m| m.1).collect::<Vec<_>>());
    println!("RAM MB (working set, private): idle {idle:.1?} open {open:.1?} closed+trim {first:.1?}");
    assert!(last.1 < second.1 + GROWTH_MB, "repeated open/close does not keep growing private bytes");
    assert!(last.0 < idle.0 + 8.0, "working set returns near idle");
}
