use std::path::{Path, PathBuf};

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
fn save_order_preserves_custom_icons() {
    let dir = TempDir::new("reorder");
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
    save_order(&paths, "Agents", &order, Some(&svc)).unwrap();

    let saved = svc.load_bitmap(&PathBuf::from(&icon)).unwrap();
    assert!(pixel_at(&saved, 64, 64)[0] > 200);
    assert!(pixel_at(&saved, 192, 64)[2] > 200);
    assert!(pixel_at(&saved, 64, 192)[1] > 200);
    assert_eq!(pixel_at(&saved, 192, 192)[3], 0);
}
