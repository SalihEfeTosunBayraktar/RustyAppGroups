//! Live timing of the peek path (Q29): the real tracker, WindowFromPoint and UI Automation over the
//! live taskbar with a synthetic cursor path (the real cursor is never moved), and the real popup
//! in probe mode (alpha 0, click-through, never activated). Isolated data copied from the user's
//! appgroups.json (read-only) so the AUMIDs match; grayscale off and APPDATA redirected, so no pin is touched.
//! Run with `cargo test --lib peek::live_tests -- --ignored --nocapture`.

use std::cell::RefCell;
use std::time::{Duration, Instant};

use windows::core::w;
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, FindWindowW, PeekMessageW, RegisterClassW, TranslateMessage,
    HWND_MESSAGE, MSG, PM_REMOVE, WINDOW_EX_STYLE, WINDOW_STYLE, WNDCLASSW,
};

use super::tracker::{PeekTarget, PeekTracker};
use crate::config::ConfigBundle;
use crate::import::test_util::{data_paths, TempDir};
use crate::model::GroupStore;
use crate::popup::LazyPopupHost;
use crate::shell::com::ComGuard;

thread_local! {
    static HOST: RefCell<Option<LazyPopupHost>> = const { RefCell::new(None) };
}

unsafe extern "system" fn controller(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let handled = HOST.with(|h| h.try_borrow_mut().ok().and_then(|mut h| h.as_mut()?.handle_message(msg, wparam, lparam)));
    match handled {
        Some(_) => LRESULT(0),
        None => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn controller_window() -> HWND {
    // SAFETY: Message-only window of this test thread.
    unsafe {
        let module = GetModuleHandleW(None).unwrap();
        let wc = WNDCLASSW { lpfnWndProc: Some(controller), hInstance: HINSTANCE(module.0), lpszClassName: w!("AppGroupRsPeekLiveCtl"), ..Default::default() };
        RegisterClassW(&wc);
        CreateWindowExW(WINDOW_EX_STYLE(0), w!("AppGroupRsPeekLiveCtl"), None, WINDOW_STYLE(0), 0, 0, 0, 0, HWND_MESSAGE, None, HINSTANCE(module.0), None).unwrap()
    }
}

/// Pumps until `until`; returns the longest single dispatch (a blocked UI thread).
fn pump(until: Instant) -> Duration {
    let mut longest = Duration::ZERO;
    let mut msg = MSG::default();
    while Instant::now() < until {
        // SAFETY: Standard pump on this thread.
        unsafe {
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                let t = Instant::now();
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
                longest = longest.max(t.elapsed());
            }
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    longest
}

/// Our pinned group buttons on the primary taskbar, found through the UIA tree (not by point).
fn our_buttons(cfg: &crate::config::PeekConfig) -> Vec<(String, RECT)> {
    use windows::core::{BSTR, VARIANT};
    use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
    use windows::Win32::UI::Accessibility::{CUIAutomation, IUIAutomation, TreeScope_Descendants, UIA_ClassNamePropertyId};
    // SAFETY: In-process UIA client on this thread; read-only queries.
    unsafe {
        let uia: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).unwrap();
        let root = uia.ElementFromHandle(FindWindowW(w!("Shell_TrayWnd"), None).unwrap()).unwrap();
        let cond = uia.CreatePropertyCondition(UIA_ClassNamePropertyId, &VARIANT::from(BSTR::from(cfg.button_class.as_str()))).unwrap();
        let all = root.FindAll(TreeScope_Descendants, &cond).unwrap();
        (0..all.Length().unwrap())
            .filter_map(|i| {
                let e = all.GetElement(i).ok()?;
                let id = e.CurrentAutomationId().ok()?.to_string();
                let aumid = id.strip_prefix(&cfg.automation_id_prefix)?.to_string();
                aumid.starts_with("AppGroupRs.Group.").then(|| (aumid, e.CurrentBoundingRectangle().ok()).1.map(|r| (id.clone(), r)))?
            })
            .collect()
    }
}

fn frame_gaps(trace: &std::path::Path, from_us: u64) -> (usize, Vec<f64>) {
    let frames: Vec<u64> = std::fs::read_to_string(trace)
        .unwrap_or_default()
        .lines()
        .filter_map(|l| {
            let mut it = l.splitn(3, ' ');
            let us: u64 = it.next()?.parse().ok()?;
            (it.nth(1)? == "pop.frame" && us >= from_us).then_some(us)
        })
        .collect();
    (frames.len(), frames.windows(2).map(|w| ((w[1] - w[0]) as f64 / 100.0).round() / 10.0).collect())
}

/// Visible windows of `class` in this process, as (left, top, right, bottom).
fn our_popups(class: &str) -> Vec<HWND> {
    use windows::Win32::UI::WindowsAndMessaging::{GetClassNameW, GetTopWindow, GetWindow, GetWindowThreadProcessId, IsWindowVisible, GW_HWNDNEXT};
    let mut out = Vec::new();
    // SAFETY: Read-only z-order walk.
    unsafe {
        let mut h = GetTopWindow(None).unwrap_or_default();
        while !h.0.is_null() {
            let mut buf = [0u16; 64];
            let n = GetClassNameW(h, &mut buf);
            let mut pid = 0;
            GetWindowThreadProcessId(h, Some(&mut pid));
            if pid == std::process::id() && IsWindowVisible(h).as_bool() && String::from_utf16_lossy(&buf[..n as usize]) == class {
                out.push(h);
            }
            h = GetWindow(h, GW_HWNDNEXT).unwrap_or_default();
        }
    }
    out
}

fn popup_rect(class: &str) -> Option<(i32, i32, i32, i32)> {
    use windows::Win32::UI::WindowsAndMessaging::GetWindowRect;
    let h = *our_popups(class).first()?;
    let mut r = RECT::default();
    // SAFETY: Our own window.
    unsafe { GetWindowRect(h, &mut r).ok()? };
    Some((r.left, r.top, r.right, r.bottom))
}

fn destroy_popups(class: &str) {
    for h in our_popups(class) {
        // SAFETY: Our own windows, on their thread.
        unsafe {
            let _ = DestroyWindow(h);
        }
    }
}

/// Z-order of our popup against the primary taskbar, and both windows' topmost flags.
fn z_report(popup_class: &str) -> String {
    use windows::Win32::UI::WindowsAndMessaging::{GetClassNameW, GetTopWindow, GetWindow, GetWindowLongPtrW, GetWindowRect, GW_HWNDNEXT, GWL_EXSTYLE, WS_EX_TOPMOST};
    let mut order = Vec::new();
    let mut r = RECT::default();
    // SAFETY: Read-only z-order walk.
    unsafe {
        let mut h = GetTopWindow(None).unwrap_or_default();
        while !h.0.is_null() {
            let mut buf = [0u16; 64];
            let n = GetClassNameW(h, &mut buf);
            let name = String::from_utf16_lossy(&buf[..n as usize]);
            if name == "Shell_TrayWnd" || name == popup_class {
                let top = GetWindowLongPtrW(h, GWL_EXSTYLE) & WS_EX_TOPMOST.0 as isize != 0;
                if name == popup_class {
                    let _ = GetWindowRect(h, &mut r);
                }
                order.push(format!("{name}(topmost={top})"));
            }
            h = GetWindow(h, GW_HWNDNEXT).unwrap_or_default();
        }
    }
    format!("{} popup rect top={} bottom={}", order.join(" > "), r.top, r.bottom)
}

fn now_us() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_micros() as u64
}

#[test]
#[ignore = "reads the live taskbar and opens an invisible probe popup"]
fn live_peek_path_timing() {
    let _com = ComGuard::new();
    let bundle = ConfigBundle::load_embedded().unwrap();
    let view = bundle.app.popup_view.clone();
    let dir = TempDir::new("peek-live");
    let trace = dir.path().join("trace.txt");
    std::env::set_var(&view.trace_env, &trace);
    std::env::set_var(&view.probe_env, "600000");
    std::env::set_var("APPDATA", dir.path());
    crate::trace::init(&view.trace_env);
    let paths = data_paths(dir.path());
    paths.ensure_dirs().unwrap();
    let user = std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap()).join("appgroup-rs").join("appgroups.json");
    std::fs::copy(&user, paths.groups_file()).unwrap();
    std::fs::write(paths.settings_file(), r#"{"UseGrayscaleIcon": false}"#).unwrap();
    let store = GroupStore::load(&paths.groups_file()).unwrap();

    let buttons = our_buttons(&view.peek);
    assert!(!buttons.is_empty(), "no pinned group button on the primary taskbar");
    let b = buttons[0].1;
    let (cx, cy) = ((b.left + b.right) / 2, (b.top + b.bottom) / 2);
    let group = store.groups.values().find(|g| buttons[0].0.ends_with(&crate::shell::lnk_write::group_app_id(&g.group_name))).unwrap().group_name.clone();
    let covered = super::taskbar::under_cursor((cx, cy), &view.peek.taskbar_classes, &[]) != super::taskbar::Under::Taskbar;
    println!("button {:?} group chars {} covered by another window: {covered}", (b.left, b.right), group.chars().count());

    let ctl = controller_window();
    let mut host = LazyPopupHost::new(bundle.clone(), paths.clone());
    host.set_controller(ctl);
    HOST.with(|h| *h.borrow_mut() = Some(host));
    // Phase B: the show/hide animation alone (no tracker, no UIA)
    let t0 = now_us();
    HOST.with(|h| h.borrow_mut().as_mut().unwrap().peek(&group, (cx, cy)));
    pump(Instant::now() + Duration::from_millis(40));
    println!("mid slide-in: {}", z_report(&view.window_class));
    pump(Instant::now() + Duration::from_millis(460));
    println!("after slide-in: {}", z_report(&view.window_class));
    let t1 = now_us();
    HOST.with(|h| h.borrow_mut().as_mut().unwrap().hide_peek());
    pump(Instant::now() + Duration::from_millis(500));
    let (n_in, gaps_in) = frame_gaps(&trace, t0);
    let (n_out, gaps_out) = frame_gaps(&trace, t1);
    println!("direct peek: frames total {n_in} (in+out), gaps {:?}", gaps_in);
    println!("direct hide: frames {n_out}, gaps {:?}", gaps_out);
    for l in std::fs::read_to_string(&trace).unwrap_or_default().lines() {
        let mut it = l.splitn(3, ' ');
        if let (Some(Ok(us)), Some(label)) = (it.next().map(str::parse::<u64>), it.nth(1)) {
            if label != "pop.frame" && us >= t0 {
                println!("  {:7.1} ms {label}", (us - t0) as f64 / 1000.0);
            }
        }
    }
    // A second peek (manager and caches warm), as every peek after the first
    let t3 = now_us();
    HOST.with(|h| h.borrow_mut().as_mut().unwrap().peek(&group, (cx, cy)));
    let shown = std::fs::read_to_string(&trace).unwrap_or_default().lines().filter_map(|l| {
        let mut it = l.splitn(3, ' ');
        let us: u64 = it.next()?.parse().ok()?;
        (it.nth(1)? == "pop.shown" && us >= t3).then_some(us)
    }).next();
    println!("warm peek: call -> pop.shown {:?} ms", shown.map(|u| (u - t3) as f64 / 1000.0));
    pump(Instant::now() + Duration::from_millis(300));
    HOST.with(|h| h.borrow_mut().as_mut().unwrap().hide_peek());
    pump(Instant::now() + Duration::from_millis(300));

    // Phase C: a peek and a click at the same point on the button open at the same place and slide the same way
    let open_rects = |click: bool| {
        HOST.with(|h| {
            let mut h = h.borrow_mut();
            let host = h.as_mut().unwrap();
            if click {
                crate::process::PopupHost::show_popup(host, &group, crate::process::ClickPoint { x: cx, y: cy });
            } else {
                host.peek(&group, (cx, cy));
            }
        });
        let first = popup_rect(&view.window_class);
        pump(Instant::now() + Duration::from_millis(400));
        (first, popup_rect(&view.window_class))
    };
    let peek_rects = open_rects(false);
    HOST.with(|h| h.borrow_mut().as_mut().unwrap().hide_peek());
    pump(Instant::now() + Duration::from_millis(500));
    let click_rects = open_rects(true);
    // A fresh host for phase A; the clicked probe popup has no close path here
    let mut fresh = LazyPopupHost::new(bundle.clone(), paths.clone());
    fresh.set_controller(ctl);
    HOST.with(|h| *h.borrow_mut() = Some(fresh));
    destroy_popups(&view.window_class);
    println!("peek  (slide start, final) {peek_rects:?}");
    println!("click (slide start, final) {click_rects:?}");
    assert_eq!(peek_rects, click_rects, "peek and click must open at the same place with the same slide");
    if covered {
        HOST.with(|h| *h.borrow_mut() = None);
        // SAFETY: Our own window.
        unsafe {
            let _ = DestroyWindow(ctl);
        }
        println!("taskbar covered: tracker path skipped");
        return;
    }
    if super::taskbar::under_cursor((cx, cy), &view.peek.taskbar_classes, &[]) != super::taskbar::Under::Taskbar {
        HOST.with(|h| *h.borrow_mut() = None);
        // SAFETY: Our own window.
        unsafe {
            let _ = DestroyWindow(ctl);
        }
        println!("taskbar covered before phase A: tracker path skipped");
        return;
    }
    let t2 = now_us();
    let mut tracker = PeekTracker::new(&view);
    tracker.attach(ctl);
    tracker.set_groups(&store);
    tracker.set_enabled(true);

    // Path: across the taskbar towards the button (new point each poll), rest 900 ms, leave upwards off the taskbar.
    let mut path: Vec<(i32, i32)> = (0..12).map(|i| (cx - 240 + i * 20, cy)).collect();
    path.extend(std::iter::repeat_n((cx, cy), 18));
    path.extend(std::iter::repeat_n((cx, b.top - 400), 14));
    let poll = Duration::from_millis(u64::from(view.peek.active_poll_ms));
    let mut slow = Vec::new();
    let mut blocked = Duration::ZERO;
    let mut shown_at = None;
    for (i, at) in path.iter().enumerate() {
        let t = Instant::now();
        HOST.with(|h| tracker.tick_at(*at, h.borrow_mut().as_mut().unwrap()));
        let took = t.elapsed();
        let open = HOST.with(|h| h.borrow().as_ref().unwrap().peek_status().0);
        if open && shown_at.is_none() {
            shown_at = Some(i);
        }
        slow.push((i, took));
        blocked = blocked.max(pump(t + poll));
    }
    pump(Instant::now() + Duration::from_millis(400));
    HOST.with(|h| *h.borrow_mut() = None);
    // SAFETY: Our own window.
    unsafe {
        let _ = DestroyWindow(ctl);
    }

    let marks: Vec<(u64, String)> = std::fs::read_to_string(&trace)
        .unwrap_or_default()
        .lines()
        .filter_map(|l| {
            let mut it = l.splitn(3, ' ');
            Some((it.next()?.parse().ok()?, it.nth(1)?.to_string()))
        })
        .collect();
    let frames: Vec<u64> = marks.iter().filter(|m| m.1 == "pop.frame" && m.0 >= t2).map(|m| m.0).collect();
    let gaps: Vec<f64> = frames.windows(2).map(|w| (w[1] - w[0]) as f64 / 1000.0).collect();
    let max_gap = gaps.iter().copied().fold(0.0, f64::max);
    println!("buttons {}, peeked button {:?}, peek open from poll {:?}", buttons.len(), (b.left, b.right), shown_at);
    for (i, took) in &slow {
        if took.as_secs_f64() > 0.002 {
            println!("poll {i:2} at {:?} took {:.1} ms", path[*i], took.as_secs_f64() * 1000.0);
        }
    }
    println!("longest single dispatch between polls {:.1} ms", blocked.as_secs_f64() * 1000.0);
    println!("pop.frame count {} gaps ms {:?} max {max_gap:.1}", frames.len(), gaps.iter().map(|g| (g * 10.0).round() / 10.0).collect::<Vec<_>>());
    let first = t2;
    for (us, label) in marks.iter().filter(|m| m.1 != "pop.frame" && m.0 >= t2) {
        println!("{:8.1} ms {label}", (us - first) as f64 / 1000.0);
    }
    assert!(shown_at.is_some(), "the peek never opened");
}

#[test]
#[ignore = "reads the live taskbar"]
fn live_uia_worker_finds_the_button() {
    let _com = ComGuard::new();
    let view = ConfigBundle::load_embedded().unwrap().app.popup_view;
    let buttons = our_buttons(&view.peek);
    let b = buttons[0].1;
    let at = ((b.left + b.right) / 2, (b.top + b.bottom) / 2);
    let w = super::worker::ProbeWorker::uia(view.peek.clone());
    let t = Instant::now();
    w.request(at);
    let found = loop {
        if let Some(f) = w.latest() {
            break Some(f);
        }
        if t.elapsed() > Duration::from_secs(3) {
            break None;
        }
        std::thread::sleep(Duration::from_millis(2));
    };
    println!("worker answer after {:?}: {found:?}", t.elapsed());
    let here = super::taskbar::ButtonProbe::new().unwrap().button_at(at, &view.peek);
    let under = super::taskbar::under_cursor(at, &view.peek.taskbar_classes, &[]);
    println!("same lookup on this thread: {here:?}, under {under:?}");
    let user = std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap()).join("appgroup-rs").join("appgroups.json");
    let store = GroupStore::load(&user).unwrap();
    let mut tr = PeekTracker::new(&view);
    tr.set_groups(&store);
    let seq: Vec<bool> = (0..10).map(|_| { std::thread::sleep(Duration::from_millis(50)); tr.group_at(at).is_some() }).collect();
    println!("tracker group_at over 10 polls: {seq:?}");
    assert!(found.is_some_and(|(_, b)| b.is_some()));
}
