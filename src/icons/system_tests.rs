//! Integration tests over real system items; they create no windows.
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use windows::core::{Interface, PCWSTR};
use windows::Win32::Foundation::HANDLE;
use windows::Win32::Graphics::Gdi::{GetObjectW, BITMAP};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, IPersistFile, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
};
use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
use windows::Win32::UI::WindowsAndMessaging::{GetIconInfo, LoadImageW, DestroyIcon, HICON, ICONINFO, IMAGE_ICON, LR_LOADFROMFILE};

use super::bitmap::Bgra;
use super::error::IconError;
use super::outputs::GridItem;
use super::service::IconService;
use super::wic::wide;
use crate::config::embedded_app;
use crate::paths::DataPaths;

const START_MENU: &str = r"C:\ProgramData\Microsoft\Windows\Start Menu\Programs";
const CALC_AUMID: &str = r"shell:AppsFolder\Microsoft.WindowsCalculator_8wekyb3d8bbwe!App";
const MIN_OPAQUE_PIXELS: usize = 500;

fn out_dir() -> PathBuf {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("out");
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn service(tag: &str) -> (IconService, PathBuf) {
    let root = std::env::temp_dir().join(format!("appgroup-rs-{tag}-{}", std::process::id()));
    let app = embedded_app();
    let paths = DataPaths::new(&root, app.paths.clone());
    (IconService::new(app.icons.clone(), paths).unwrap(), root)
}

pub(super) fn make_lnk(path: &Path, target: &str, args: &str) {
    // SAFETY: Test-thread STA COM use; the link object is local.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).unwrap();
        link.SetPath(PCWSTR(wide(target).as_ptr())).unwrap();
        link.SetArguments(PCWSTR(wide(args).as_ptr())).unwrap();
        link.cast::<IPersistFile>().unwrap().Save(PCWSTR(wide(&path.to_string_lossy()).as_ptr()), true).unwrap();
    }
}

fn first_lnks(dir: &Path, limit: usize, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = entry.path();
        if out.len() >= limit {
            return;
        }
        if p.is_dir() {
            first_lnks(&p, limit, out);
        } else if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk")) {
            out.push(p);
        }
    }
}

/// Asserts a 256 px, visibly non-empty PNG and copies it to tests/out.
fn check_png(svc: &IconService, item: &Path, name: &str) -> Bgra {
    let out = svc.icon_for(item).unwrap_or_else(|e| panic!("{}: {e}", item.display()));
    let img = svc.load_bitmap(&out.png).unwrap();
    assert_eq!((img.width, img.height), (256, 256), "{}", item.display());
    let opaque = img.data.chunks_exact(4).filter(|p| p[3] > 128).count();
    assert!(opaque > MIN_OPAQUE_PIXELS, "{} nearly empty ({opaque})", item.display());
    std::fs::copy(&out.png, out_dir().join(format!("{name}.png"))).unwrap();
    img
}

#[test]
fn system_exe_folder_and_start_menu_items_give_256px_pngs() {
    let (svc, root) = service("sys");
    check_png(&svc, Path::new(r"C:\Windows\explorer.exe"), "explorer");
    check_png(&svc, Path::new(r"C:\Windows\System32\notepad.exe"), "notepad");
    check_png(&svc, Path::new(r"C:\Windows\System32"), "folder_system32");
    let mut lnks = Vec::new();
    first_lnks(Path::new(START_MENU), 4, &mut lnks);
    assert!(!lnks.is_empty());
    for (i, lnk) in lnks.iter().enumerate() {
        check_png(&svc, lnk, &format!("startmenu_{i}"));
    }
    std::fs::remove_dir_all(root).ok();
}

#[test]
fn apps_folder_lnk_resolves_through_the_shell_item() {
    let (svc, root) = service("uwp");
    let lnk = root.join("Calculator.lnk");
    make_lnk(&lnk, r"C:\Windows\explorer.exe", CALC_AUMID);
    check_png(&svc, &lnk, "uwp_calculator");
    std::fs::remove_dir_all(root).ok();
}

#[test]
fn second_call_hits_the_cache_and_concurrent_calls_share_one_extraction() {
    let (svc, root) = service("cache");
    let svc = Arc::new(svc);
    let item = PathBuf::from(r"C:\Windows\System32\mstsc.exe");
    let threads: Vec<_> = (0..4).map(|_| {
        let (s, p) = (svc.clone(), item.clone());
        std::thread::spawn(move || s.icon_for(&p).unwrap().png)
    }).collect();
    let pngs: Vec<PathBuf> = threads.into_iter().map(|t| t.join().unwrap()).collect();
    assert!(pngs.windows(2).all(|w| w[0] == w[1]));
    assert!(svc.icon_for(&item).unwrap().bitmap.is_none());
    let index = std::fs::read_to_string(root.join("icon_cache.json")).unwrap();
    assert!(index.contains("mstsc.exe|"));
    std::fs::remove_dir_all(root).ok();
}

#[test]
fn worker_job_that_overruns_times_out() {
    let (svc, root) = service("timeout");
    let r = svc.worker.run(Duration::from_millis(50), "slow", |_| std::thread::sleep(Duration::from_millis(400)));
    assert!(matches!(r, Err(IconError::Timeout(_))));
    std::fs::remove_dir_all(root).ok();
}

fn loaded_size(file: &Path, want: i32) -> i32 {
    // SAFETY: Valid NUL-terminated path; the icon and its bitmaps are released before returning.
    unsafe {
        let handle = LoadImageW(None, PCWSTR(wide(&file.to_string_lossy()).as_ptr()), IMAGE_ICON, want, want, LR_LOADFROMFILE).unwrap();
        let icon = HICON(handle.0);
        let mut info = ICONINFO::default();
        GetIconInfo(icon, &mut info).unwrap();
        let mut bm = BITMAP::default();
        GetObjectW(info.hbmColor, std::mem::size_of::<BITMAP>() as i32, Some(&mut bm as *mut _ as *mut _));
        let _ = windows::Win32::Graphics::Gdi::DeleteObject(info.hbmColor);
        let _ = windows::Win32::Graphics::Gdi::DeleteObject(info.hbmMask);
        let _ = DestroyIcon(icon);
        let _ = HANDLE::default();
        bm.bmWidth
    }
}

#[test]
fn grid_icon_and_ico_files_load_at_16_32_256() {
    let (svc, root) = service("ico");
    let sys = Path::new(r"C:\Windows\System32");
    let items: Vec<GridItem> = ["notepad.exe", "msinfo32.exe", "calc.exe", "cmd.exe", "charmap.exe", "taskmgr.exe", "mstsc.exe", "magnify.exe"]
        .iter().map(|n| GridItem::from(sys.join(n))).chain([GridItem::from(PathBuf::from(r"C:\Windows\explorer.exe"))]).collect();
    assert!(items.iter().all(|p| p.path.exists()), "fixture items must exist");
    let grid = svc.render_grid(&items, 3).unwrap();
    assert!(grid.data.chunks_exact(4).filter(|p| p[3] > 128).count() > 5000);
    svc.write_png(&grid, &out_dir().join("grid3.png")).unwrap();
    svc.write_png(&svc.render_grid(&items[..2], 2).unwrap(), &out_dir().join("grid2_two_items.png")).unwrap();
    assert!(svc.render_grid(&items[..5], 3).is_err());
    let (ico, bw) = (out_dir().join("grid3.ico"), out_dir().join("grid3_bw.ico"));
    svc.write_ico(&grid, &ico).unwrap();
    svc.write_bw_ico(&grid, &bw).unwrap();
    for file in [&ico, &bw] {
        for size in [16, 32, 256] {
            assert_eq!(loaded_size(file, size), size, "{} at {size}", file.display());
        }
    }
    let gray = svc.load_bitmap(&bw).unwrap();
    assert!(gray.data.chunks_exact(4).filter(|p| p[3] > 0).all(|p| p[0].abs_diff(p[1]) <= 1 && p[1].abs_diff(p[2]) <= 1));
    std::fs::remove_dir_all(root).ok();
}

#[test]
fn app_icon_asset_loads_at_all_standard_windows_dpi_sizes() {
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
    let ico = assets.join("appgroup-rs.ico");
    // Tüm standart Windows DPI boyutlarında LoadImageW doğrulaması / Verify LoadImageW across all standard Windows DPI sizes
    for size in [16, 20, 24, 32, 40, 48, 64, 96, 128, 256] {
        assert_eq!(loaded_size(&ico, size), size, "{} at {size}", ico.display());
    }
    let (svc, root) = service("applogo");
    let logo = svc.load_bitmap(&assets.join("logo.png")).unwrap();
    assert_eq!((logo.width, logo.height), (256, 256));
    assert!(logo.data.chunks_exact(4).filter(|p| p[3] > 128).count() > MIN_OPAQUE_PIXELS);
    std::fs::remove_dir_all(root).ok();
}
