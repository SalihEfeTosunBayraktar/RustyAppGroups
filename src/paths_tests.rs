use super::*;
use crate::config::embedded_app;

fn paths(root: &Path) -> DataPaths {
    DataPaths::new(root, embedded_app().paths.clone())
}

#[test]
fn builds_all_locations_under_injected_root() {
    let p = paths(Path::new("X:/data"));
    assert_eq!(p.groups_file(), Path::new("X:/data").join("appgroups.json"));
    assert_eq!(p.settings_file(), Path::new("X:/data").join("settings.json"));
    assert_eq!(p.icon_cache_file(), Path::new("X:/data").join("icon_cache.json"));
    assert!(p.groups_dir().ends_with("Groups"));
    assert!(p.icons_dir().ends_with("Icons"));
    assert!(p.start_shortcuts_dir().ends_with("StartAppShortcuts"));
}

#[test]
fn ensure_dirs_creates_folders_in_temp_root() {
    let root = std::env::temp_dir().join(format!("appgroup-rs-paths-{}", std::process::id()));
    let p = paths(&root);
    p.ensure_dirs().unwrap();
    assert!(p.groups_dir().is_dir() && p.icons_dir().is_dir() && p.start_shortcuts_dir().is_dir());
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn local_appdata_root_uses_data_dir_name() {
    let names = embedded_app().paths.clone();
    if let Ok(p) = DataPaths::from_local_appdata(names) {
        assert!(p.root().ends_with("appgroup-rs"));
    }
}
