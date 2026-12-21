use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use super::grayscale::{bw_path, needs_regen, remove_stale_bw, GenTracker};
use super::reorder::save_order;
use crate::config::embedded_app;
use crate::icons::{Bgra, GridItem, IconService};
use crate::import::test_util::{data_paths, TempDir};
use crate::model::{Group, GroupStore, PathData};

fn solid_png(service: &IconService, file: &Path, b: u8, g: u8, r: u8) {
    let mut img = Bgra::transparent(64, 64);
    for px in img.data.as_chunks_mut::<4>().0 {
        px.copy_from_slice(&[b, g, r, 255]);
    }
    service.write_png(&img, file).unwrap();
}

fn pixel_at(img: &Bgra, x: u32, y: u32) -> [u8; 4] {
    let i = ((y * img.width + x) * 4) as usize;
    [img.data[i], img.data[i + 1], img.data[i + 2], img.data[i + 3]]
}

fn set_mtime(file: &Path, when: SystemTime) {
    let handle = std::fs::File::options().write(true).open(file).unwrap();
    handle.set_modified(when).unwrap();
}

#[test]
fn needs_regen_handles_missing_newer_and_current_bw_icons() {
    let dir = TempDir::new("gray-regen");
    let icon = dir.path().join("G_grid.ico");
    let bw = bw_path(&icon, "_bw.ico").unwrap();
    std::fs::write(&icon, b"color").unwrap();
    assert!(needs_regen(&icon, &bw));

    std::fs::write(&bw, b"bw").unwrap();
    let base = SystemTime::now() - Duration::from_secs(60);
    set_mtime(&icon, base);
    set_mtime(&bw, base);
    assert!(!needs_regen(&icon, &bw));

    set_mtime(&bw, base + Duration::from_secs(5));
    assert!(!needs_regen(&icon, &bw));

    set_mtime(&icon, base + Duration::from_secs(10));
    assert!(needs_regen(&icon, &bw));
}

#[test]
fn gen_tracker_skips_stale_op_without_blocking_other_group() {
    let mut tracker = GenTracker::default();
    let open_a = tracker.claim("Agents");
    let restore_a = tracker.claim("agents");
    let open_b = tracker.claim("Launcher's");

    assert!(!tracker.is_current("Agents", open_a));
    assert!(tracker.is_current("Agents", restore_a));
    assert!(tracker.is_current("Launcher's", open_b));
}

#[test]
fn remove_stale_bw_deletes_existing_and_ignores_missing() {
    let dir = TempDir::new("gray-remove");
    let icon = dir.path().join("Agents_grid.ico");
    let bw = bw_path(&icon, "_bw.ico").unwrap();
    remove_stale_bw(&icon, "_bw.ico");
    std::fs::write(&bw, b"old").unwrap();
    assert!(bw.is_file());
    remove_stale_bw(&icon, "_bw.ico");
    assert!(!bw.exists());
}

#[test]
fn render_grid_keeps_missing_target_when_custom_icon_png_exists() {
    let dir = TempDir::new("grid-custom");
    let app = embedded_app();
    let svc = IconService::new(app.icons.clone(), data_paths(dir.path())).unwrap();
    let red = dir.path().join("red.png");
    let green = dir.path().join("green.png");
    let blue = dir.path().join("blue.png");
    solid_png(&svc, &red, 0, 0, 255);
    solid_png(&svc, &green, 0, 255, 0);
    solid_png(&svc, &blue, 255, 0, 0);

    // 3 öğe: ilki diskte yok ama özel PNG'si var; 3 hücreli düzende (0,0) kırmızı, (1,0) yeşil, (0,1) mavi kalmalı
    // 3 items: first is missing on disk but has a custom PNG; 3-cell layout keeps (0,0) red, (1,0) green, (0,1) blue
    let items = vec![
        GridItem::new(dir.path().join("missing.lnk"), red.to_str()),
        GridItem::new(dir.path().join("second.lnk"), green.to_str()),
        GridItem::new(dir.path().join("third.lnk"), blue.to_str()),
    ];
    let grid = svc.render_grid(&items, 2).unwrap();
    assert!(pixel_at(&grid, 64, 64)[2] > 200);
    assert!(pixel_at(&grid, 192, 64)[1] > 200);
    assert!(pixel_at(&grid, 64, 192)[0] > 200);
    assert_eq!(pixel_at(&grid, 192, 192)[3], 0);
}

#[test]
fn save_order_preserves_custom_icons_and_removes_stale_bw_icon() {
    let dir = TempDir::new("reorder-bw");
    let app = embedded_app();
    let paths = data_paths(dir.path());
    let svc = IconService::new(app.icons.clone(), paths.clone()).unwrap();
    let red = dir.path().join("red.png");
    let green = dir.path().join("green.png");
    let blue = dir.path().join("blue.png");
    solid_png(&svc, &red, 0, 0, 255);
    solid_png(&svc, &green, 0, 255, 0);
    solid_png(&svc, &blue, 255, 0, 0);

    let icon = dir.path().join("Agents_grid.ico");
    let bw = bw_path(&icon, &app.popup_view.bw_icon_suffix).unwrap();
    std::fs::write(&bw, b"stale").unwrap();

    let mut group = Group::named("Agents");
    group.group_icon = icon.to_string_lossy().into_owned();
    let p1 = dir.path().join("missing1.lnk").to_string_lossy().into_owned();
    let p2 = dir.path().join("missing2.lnk").to_string_lossy().into_owned();
    let p3 = dir.path().join("missing3.lnk").to_string_lossy().into_owned();
    group.path.insert(p1.clone(), PathData { icon: Some(red.to_string_lossy().into_owned()), ..PathData::default() });
    group.path.insert(p2.clone(), PathData { icon: Some(green.to_string_lossy().into_owned()), ..PathData::default() });
    group.path.insert(p3.clone(), PathData { icon: Some(blue.to_string_lossy().into_owned()), ..PathData::default() });

    let mut store = GroupStore::default();
    store.add(group);
    store.save(&paths.groups_file(), paths.temp_suffix()).unwrap();

    let order = vec![p3, p1, p2];
    save_order(&paths, "Agents", &order, Some(&svc), &app.popup_view.bw_icon_suffix).unwrap();

    assert!(!bw.exists());
    let saved = svc.load_bitmap(&PathBuf::from(&icon)).unwrap();
    assert!(pixel_at(&saved, 64, 64)[0] > 200);
    assert!(pixel_at(&saved, 192, 64)[2] > 200);
    assert!(pixel_at(&saved, 64, 192)[1] > 200);
    assert_eq!(pixel_at(&saved, 192, 192)[3], 0);
}

#[test]
fn restore_points_back_at_colour_and_renotifies_unless_reopened() {
    use crate::shell::com::ComGuard;
    use crate::shell::lnk_write::{group_lnk_spec, write_lnk};
    use std::sync::{Arc, Mutex};
    let _com = ComGuard::new();
    let dir = TempDir::new("gray-restore");
    let (icon, bw) = (dir.path().join("Q31_grid.ico"), dir.path().join("Q31_grid_bw.ico"));
    let lnk = dir.path().join("Q31.lnk");
    write_lnk(&lnk, &group_lnk_spec("Q31Restore", Path::new(r"C:\x\RustyAppGroups.exe"), &bw)).unwrap();
    let seen = Arc::new(Mutex::new(Vec::<PathBuf>::new()));
    let log = seen.clone();
    let notify = move |p: &Path| log.lock().unwrap().push(p.to_path_buf());
    super::grayscale::restore_at(Some(dir.path().to_path_buf()), "Q31Restore".into(), icon.clone(), 30, notify).join().unwrap();
    let info = crate::shell::lnk::read_lnk(&lnk).unwrap();
    assert_eq!(info.icon_path.to_lowercase(), icon.to_string_lossy().to_lowercase());
    // Once for the rewrite, once more after the delay (the taskbar may have dropped the first)
    assert_eq!(*seen.lock().unwrap(), vec![lnk.clone(), lnk.clone()]);
    // A newer open of the same group cancels the delayed report of the older close
    seen.lock().unwrap().clear();
    let log = seen.clone();
    let late = super::grayscale::restore_at(Some(dir.path().to_path_buf()), "Q31Restore".into(), icon.clone(), 300, move |p: &Path| log.lock().unwrap().push(p.to_path_buf()));
    std::thread::sleep(Duration::from_millis(100));
    super::grayscale::restore_at(None, "Q31Restore".into(), icon, 0, |_: &Path| {}).join().unwrap();
    late.join().unwrap();
    assert!(seen.lock().unwrap().is_empty(), "unchanged shortcut, superseded renotify: {:?}", seen.lock().unwrap());
}
