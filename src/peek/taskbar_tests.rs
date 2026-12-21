use windows::core::w;
use windows::Win32::Foundation::RECT;
use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, GetWindowRect};

use super::taskbar::{aumid_of, contains, under_cursor, ButtonProbe, Under};
use crate::config::ConfigBundle;
use crate::shell::com::ComGuard;

#[test]
fn aumid_is_taken_after_the_prefix() {
    assert_eq!(aumid_of("Appid: AppGroupRs.Group.ab12", "Appid: "), Some("AppGroupRs.Group.ab12"));
    assert_eq!(aumid_of("StartButton", "Appid: "), None);
    assert_eq!(aumid_of("Appid: ", "Appid: "), None);
}

#[test]
fn rect_contains_is_right_bottom_exclusive() {
    let r = RECT { left: 10, top: 20, right: 30, bottom: 40 };
    assert!(contains(&r, (10, 20)) && contains(&r, (29, 39)));
    assert!(!contains(&r, (30, 20)) && !contains(&r, (10, 40)));
}

/// Live, read-only: samples points across the primary taskbar (no cursor movement) and times both probes.
#[test]
#[ignore = "reads the live taskbar"]
fn live_taskbar_probe_cost() {
    let _com = ComGuard::new();
    let cfg = ConfigBundle::load_embedded().unwrap().app.popup_view.peek;
    let mut r = RECT::default();
    // SAFETY: Plain window queries.
    unsafe { GetWindowRect(FindWindowW(w!("Shell_TrayWnd"), None).unwrap(), &mut r).unwrap() };
    let ws0 = working_set_mb();
    let t0 = std::time::Instant::now();
    let probe = ButtonProbe::new().unwrap();
    println!("probe create {:?}", t0.elapsed());
    let y = (r.top + r.bottom) / 2;
    let (mut hits, mut uia, mut cheap) = (Vec::new(), Vec::new(), Vec::new());
    for x in (r.left..r.right).step_by(22) {
        let t = std::time::Instant::now();
        let on = under_cursor((x, y), &cfg.taskbar_classes, &[]) == Under::Taskbar;
        cheap.push(t.elapsed().as_secs_f64() * 1e6);
        let t = std::time::Instant::now();
        let b = probe.button_at((x, y), &cfg);
        uia.push(t.elapsed().as_secs_f64() * 1000.0);
        if let (true, Some(b)) = (on, b) {
            hits.push(b.aumid);
        }
    }
    hits.dedup();
    let med = |v: &mut Vec<f64>| { v.sort_by(f64::total_cmp); v[v.len() / 2] };
    println!("under_cursor us median {:.1} max {:.1}", med(&mut cheap), cheap.last().unwrap());
    println!("button_at ms median {:.2} max {:.2} n={}", med(&mut uia), uia.last().unwrap(), uia.len());
    println!("buttons {hits:?}");
    println!("working set {ws0:.1} MB before UIA, {:.1} MB after create + lookups", working_set_mb());
}

fn working_set_mb() -> f64 {
    use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
    use windows::Win32::System::Threading::GetCurrentProcess;
    let mut pmc = PROCESS_MEMORY_COUNTERS::default();
    // SAFETY: Sized counters struct for our own process.
    unsafe { GetProcessMemoryInfo(GetCurrentProcess(), &mut pmc, std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32).unwrap() };
    pmc.WorkingSetSize as f64 / 1048576.0
}
