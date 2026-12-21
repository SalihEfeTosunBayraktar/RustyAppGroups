use std::path::{Path, PathBuf};

use super::bitmap::Bgra;
use super::legacy::is_legacy_link_cache;
use super::service::IconService;
use crate::config::embedded_app;
use crate::paths::DataPaths;

const HASH: &str = "a480d3a965cc3b7f";
const RED: [u8; 4] = [0, 0, 255, 255];

fn solid(edge: u32) -> Bgra {
    Bgra::from_raw(edge, edge, RED.repeat((edge * edge) as usize)).unwrap()
}

#[test]
fn legacy_pattern_matches_only_link_cache_names_inside_the_icons_dir() {
    let dir = Path::new(r"C:\data\Icons");
    let lnk = Path::new(r"C:\Desk\ChatGPT.lnk");
    let name = format!("ChatGPT.lnk_{HASH}.png");
    assert!(is_legacy_link_cache(dir, lnk, &dir.join(&name)));
    assert!(is_legacy_link_cache(dir, lnk, &dir.join(name.to_uppercase().replace("PNG", "png"))));
    assert!(!is_legacy_link_cache(dir, lnk, &Path::new(r"C:\Pictures").join(&name)), "outside the cache dir");
    assert!(!is_legacy_link_cache(dir, lnk, &dir.join(format!("ChatGPT_{HASH}.png"))), "own cache naming");
    assert!(!is_legacy_link_cache(dir, lnk, &dir.join("ChatGPT.lnk_short.png")));
    assert!(!is_legacy_link_cache(dir, Path::new(r"C:\Apps\ChatGPT.exe"), &dir.join(&name)), "not a shortcut");
}

fn service(tag: &str) -> (IconService, PathBuf) {
    let root = std::env::temp_dir().join(format!("appgroup-rs-{tag}-{}", std::process::id()));
    let app = embedded_app();
    let svc = IconService::new(app.icons.clone(), DataPaths::new(&root, app.paths.clone())).unwrap();
    (svc, root)
}

#[test]
fn imported_overlay_png_is_ignored_for_a_shortcut_but_a_real_custom_icon_is_kept() {
    let (svc, root) = service("legacy");
    let lnk = root.join("Explorer.lnk");
    super::system_tests::make_lnk(&lnk, r"C:\Windows\explorer.exe", "");
    let legacy = root.join("Icons").join(format!("Explorer.lnk_{HASH}.png"));
    let chosen = root.join("chosen.png");
    svc.write_png(&solid(40), &legacy).unwrap();
    svc.write_png(&solid(40), &chosen).unwrap();
    assert_eq!(svc.usable_custom(&lnk, Some(&legacy)), None);
    assert_eq!(svc.usable_custom(&lnk, Some(&chosen)), Some(chosen.as_path()));
    let from_shortcut = svc.icon_scaled(&lnk, Some(&legacy), 64).unwrap();
    let from_choice = svc.icon_scaled(&lnk, Some(&chosen), 64).unwrap();
    let reds = |b: &Bgra| b.data.chunks_exact(4).filter(|p| p[..4] == RED).count();
    assert_eq!(reds(&from_shortcut), 0, "legacy PNG must not be drawn");
    assert_eq!(reds(&from_choice), 64 * 64);
    std::fs::remove_dir_all(root).ok();
}
