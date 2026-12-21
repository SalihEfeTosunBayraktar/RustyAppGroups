//! Per-component private-bytes probe for the memory kept after the first form window.
//! Run with `cargo test --lib mem_probe -- --ignored --nocapture`.

use std::path::Path;
use std::time::Duration;

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{DestroyWindow, SendMessageW, WM_PAINT};
use windows::Win32::Graphics::Direct2D::{D2D1CreateFactory, ID2D1Factory, D2D1_FACTORY_TYPE_SINGLE_THREADED};
use windows::Win32::Graphics::DirectWrite::{DWriteCreateFactory, IDWriteFactory, DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_WEIGHT_NORMAL};

use super::host::WindowsHost;
use super::host_tests::{memory, pump, seed, trimmed};
use crate::config::ConfigBundle;
use crate::icons::{IconService, Wic};
use crate::import::test_util::{data_paths, TempDir};
use crate::shell::com::ComGuard;
use crate::ui_common::dwrite::text_format;

const SETTLE: Duration = Duration::from_millis(400);
const SAMPLE_TEXT: &str = "Sample";

fn stage(label: &str, before: &mut (f64, f64)) {
    pump(SETTLE);
    let now = memory();
    println!("{label:<34} private {:>6.1} MB (+{:>5.1})   working set {:>6.1} MB", now.1, now.1 - before.1, now.0);
    *before = now;
}

fn paint(hwnd: Option<HWND>) {
    if let Some(h) = hwnd {
        // SAFETY: Our own live, hidden window; WM_PAINT is sent by hand because hidden windows get none.
        unsafe { SendMessageW(h, WM_PAINT, WPARAM(0), LPARAM(0)) };
    }
}

fn dwrite_stage(dw: &IDWriteFactory) {
    let fmt = text_format(dw, "Segoe UI", 12.0, DWRITE_FONT_WEIGHT_NORMAL, Default::default(), Default::default()).unwrap();
    let text: Vec<u16> = SAMPLE_TEXT.encode_utf16().collect();
    // SAFETY: Measures one short string to force font collection loading.
    unsafe { dw.CreateTextLayout(&text, &fmt, 100.0, 20.0).unwrap() };
}

#[test]
#[ignore = "creates hidden windows; run explicitly"]
fn mem_probe_components() {
    let _com = ComGuard::new();
    let cfg = ConfigBundle::load_embedded().unwrap();
    std::env::set_var(&cfg.app.forms.hidden_env, "1");
    let dir = TempDir::new("mem-probe");
    seed(dir.path());
    let mut last = trimmed();
    println!("baseline (trimmed)                 private {:>6.1} MB   working set {:>6.1} MB", last.1, last.0);
    // SAFETY: Plain factory creation on this thread.
    let d2d: ID2D1Factory = unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None).unwrap() };
    stage("+ Direct2D factory", &mut last);
    // SAFETY: Plain factory creation.
    let dw: IDWriteFactory = unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED).unwrap() };
    dwrite_stage(&dw);
    stage("+ DirectWrite factory + layout", &mut last);
    let wic = Wic::new().unwrap();
    stage("+ WIC factory", &mut last);
    let paths = data_paths(dir.path());
    let icons = IconService::new(cfg.app.icons.clone(), paths).unwrap();
    icons.icon_for(Path::new(r"C:\Windows\System32\notepad.exe")).unwrap();
    stage("+ shell icon extraction (worker)", &mut last);
    let mut host = WindowsHost::new(cfg, data_paths(dir.path()));
    host.show_main();
    stage("+ hidden main window created", &mut last);
    paint(host.main);
    stage("+ main window first paint", &mut last);
    host.show_editor(Some("1"));
    paint(host.editors.first().map(|e| e.1));
    stage("+ editor created and painted", &mut last);
    host.show_settings();
    paint(host.settings_window);
    stage("+ settings created and painted", &mut last);
    let open: Vec<HWND> = host.main.into_iter().chain(host.settings_window).chain(host.editors.iter().map(|e| e.1)).collect();
    // SAFETY: Our own windows, destroyed on their thread.
    open.iter().for_each(|h| unsafe { drop(DestroyWindow(*h)) });
    pump(SETTLE);
    let closed = trimmed();
    println!("all windows closed + trim          private {:>6.1} MB   working set {:>6.1} MB", closed.1, closed.0);
    drop((d2d, dw, wic, icons));
    let kept = trimmed();
    println!("factories dropped + trim           private {:>6.1} MB   working set {:>6.1} MB", kept.1, kept.0);
}

#[test]
#[ignore = "creates hidden windows; run explicitly"]
fn mem_probe_main_only_retention() {
    let _com = ComGuard::new();
    let cfg = ConfigBundle::load_embedded().unwrap();
    std::env::set_var(&cfg.app.forms.hidden_env, "1");
    let dir = TempDir::new("mem-probe-main");
    seed(dir.path());
    let mut host = WindowsHost::new(cfg, data_paths(dir.path()));
    let base = trimmed();
    for round in 1..=3 {
        host.show_main();
        paint(host.main);
        pump(SETTLE);
        let open = memory();
        // SAFETY: Our own window.
        host.main.into_iter().for_each(|h| unsafe { drop(DestroyWindow(h)) });
        pump(SETTLE);
        let closed = trimmed();
        println!("round {round}: open private {:.1} MB, closed+trim private {:.1} MB (baseline {:.1})", open.1, closed.1, base.1);
    }
}

#[test]
#[ignore = "creates hidden windows; run explicitly"]
fn open_window_recolours_when_app_theme_changes() {
    use crate::model::Settings;
    let _com = ComGuard::new();
    let cfg = ConfigBundle::load_embedded().unwrap();
    std::env::set_var(&cfg.app.forms.hidden_env, "1");
    let dir = TempDir::new("theme-recolour");
    // A seeded group keeps the first-run AppGroup import offer (a modal dialog) from appearing
    seed(dir.path());
    let paths = data_paths(dir.path());
    let mut host = WindowsHost::new(cfg, paths.clone());
    host.show_main();
    let hwnd = host.main.unwrap();
    let dark_of = |h: HWND| {
        // SAFETY: USERDATA of our live form window points to its state.
        let cell = unsafe { (windows::Win32::UI::WindowsAndMessaging::GetWindowLongPtrW(h, windows::Win32::UI::WindowsAndMessaging::GWLP_USERDATA) as *const crate::forms::window_proc::FormCell).as_ref().unwrap() };
        cell.borrow().dark
    };
    for dark in [true, false] {
        let settings = Settings { app_theme: if dark { "Dark" } else { "Light" }.into(), ..Settings::default() };
        settings.save(&paths.settings_file(), paths.temp_suffix()).unwrap();
        host.apply_theme();
        pump(SETTLE);
        assert_eq!(dark_of(hwnd), dark);
    }
    // SAFETY: Our own window.
    unsafe { drop(DestroyWindow(hwnd)) };
}
