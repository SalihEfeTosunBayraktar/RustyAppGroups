use super::bitmap::{fit_size, Bgra};
use super::cache::{cache_key, hash_hex, png_path, CacheIndex};
use super::gray::grayscale;
use super::grid::{grid_allowed, grid_edge, layout, Cell};
use super::ico::{build_ico, IcoFrame};
use super::source::expand_env;
use crate::config::embedded_app;

fn cfg() -> crate::config::IconConfig {
    embedded_app().icons.clone()
}

fn temp_dir(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("appgroup-rs-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn grid_edge_follows_ceil_sqrt_with_two_as_diagonal() {
    let edges: Vec<u32> = (0..=9).map(grid_edge).collect();
    assert_eq!(edges, [0, 1, 2, 2, 2, 3, 3, 3, 3, 3]);
}

#[test]
fn two_items_sit_on_the_diagonal_with_padding() {
    let cells = layout(2, 256, &cfg());
    assert_eq!(cells[0], Cell { x: 5, y: 133, size: 118 });
    assert_eq!(cells[1], Cell { x: 133, y: 5, size: 118 });
}

#[test]
fn four_and_nine_items_fill_row_major() {
    let c = cfg();
    let four = layout(4, 256, &c);
    assert_eq!((four[1].x, four[1].y, four[2].x, four[2].y), (133, 5, 5, 133));
    let nine = layout(9, 256, &c);
    assert_eq!(nine[8], Cell { x: 85 * 2 + 5, y: 85 * 2 + 5, size: 75 });
    assert_eq!(layout(1, 256, &c)[0], Cell { x: 5, y: 5, size: 246 });
}

#[test]
fn grid3_needs_nine_items() {
    let c = cfg();
    assert!(!grid_allowed(3, 8, &c) && grid_allowed(3, 9, &c));
    assert!(grid_allowed(2, 1, &c) && !grid_allowed(2, 0, &c));
}

#[test]
fn ico_header_and_directory_bytes_are_exact() {
    let ico = build_ico(&[IcoFrame { size: 256, png: vec![1, 2, 3] }, IcoFrame { size: 16, png: vec![9; 5] }]);
    assert_eq!(&ico[..6], [0, 0, 1, 0, 2, 0]);
    assert_eq!(&ico[6..16], [0, 0, 0, 0, 1, 0, 32, 0, 3, 0]);
    assert_eq!(u32::from_le_bytes(ico[18..22].try_into().unwrap()), 38);
    assert_eq!(&ico[22..26], [16, 16, 0, 0]);
    assert_eq!(u32::from_le_bytes(ico[34..38].try_into().unwrap()), 41);
    assert_eq!(ico.len(), 38 + 3 + 5);
}

#[test]
fn grayscale_uses_luma_weights_and_keeps_alpha() {
    let src = Bgra::from_raw(1, 2, vec![0, 0, 255, 128, 255, 0, 0, 255]).unwrap();
    let gray = grayscale(&src, &cfg());
    assert_eq!(gray.data, [76, 76, 76, 128, 29, 29, 29, 255]);
}

#[test]
fn premultiply_round_trip_is_close() {
    let src = Bgra::from_raw(1, 1, vec![200, 100, 50, 128]).unwrap();
    let back = Bgra::from_premultiplied(1, 1, src.premultiplied()).unwrap();
    assert!(back.data.iter().zip(&src.data).all(|(a, b)| a.abs_diff(*b) <= 2));
}

#[test]
fn fit_size_keeps_aspect() {
    assert_eq!(fit_size(32, 16, 256), (256, 128));
    assert_eq!(fit_size(0, 0, 256), (256, 256));
}

#[test]
fn hash_is_stable_fnv1a_hex() {
    assert_eq!(hash_hex(""), "cbf29ce484222325");
    assert_eq!(hash_hex("a"), "af63dc4c8601ec8c");
}

#[test]
fn cache_key_has_path_ticks_size_and_names_are_sanitized() {
    let dir = temp_dir("key");
    let file = dir.join("my app.exe");
    std::fs::write(&file, b"12345").unwrap();
    let key = cache_key(&file).unwrap();
    let parts: Vec<&str> = key.rsplitn(3, '|').collect();
    assert_eq!(parts[0], "5");
    assert!(parts[1].parse::<u64>().unwrap() > 637_000_000_000_000_000);
    let png = png_path(&dir, &file, &key);
    let name = png.file_name().unwrap().to_string_lossy().into_owned();
    assert!(name.starts_with("my_app_") && name.ends_with(".png") && name.len() == "my_app_".len() + 16 + 4);
    assert!(cache_key(&dir.join("missing")).is_none());
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn index_drops_entries_with_missing_png_on_load() {
    let dir = temp_dir("index");
    let (alive, gone) = (dir.join("a.png"), dir.join("b.png"));
    std::fs::write(&alive, b"x").unwrap();
    let mut index = CacheIndex::default();
    index.insert("k1".into(), &alive);
    index.insert("k2".into(), &gone);
    let file = dir.join("icon_cache.json");
    index.save(&file, ".tmp").unwrap();
    let loaded = CacheIndex::load(&file);
    assert_eq!(loaded.len(), 1);
    assert_eq!(loaded.get("k1"), Some(alive));
    assert!(loaded.get("k2").is_none());
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn expand_env_replaces_known_variables_only() {
    std::env::set_var("APPGROUP_RS_TEST_VAR", "C:\\x");
    assert_eq!(expand_env("%APPGROUP_RS_TEST_VAR%\\a.ico"), "C:\\x\\a.ico");
    assert_eq!(expand_env("%NO_SUCH_VAR_Q3%\\a"), "%NO_SUCH_VAR_Q3%\\a");
}
