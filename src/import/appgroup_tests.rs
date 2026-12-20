use std::path::{Path, PathBuf};

use serde_json::json;

use super::appgroup::*;
use super::appgroup_settings::import_settings;
use super::test_util::*;
use super::{apply, ImportOptions};
use crate::model::GroupStore;
use crate::shell::com::ComGuard;
use crate::shell::lnk::read_lnk;

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap().flatten() {
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).unwrap();
        }
    }
}

fn lower(path: impl AsRef<Path>) -> String {
    path.as_ref().to_string_lossy().to_lowercase()
}

/// Synthetic AppGroup data dir: a subgroup, a Start-menu shortcut, inside and outside item icons.
fn synthetic_source(root: &Path, outside: &Path) -> PathBuf {
    let src = data_paths(root);
    let inner = write_group_files(&src, "Inner");
    let outer = write_group_files(&src, "Outer");
    std::fs::create_dir_all(src.start_shortcuts_dir()).unwrap();
    std::fs::create_dir_all(src.icons_dir()).unwrap();
    let start = touch(&src.start_shortcuts_dir(), "Calc.lnk");
    let custom = touch(&src.icons_dir(), "custom.png");
    let foreign = touch(outside, "foreign.png");
    let sub = src.groups_dir().join("Inner").join("Inner.lnk");
    std::fs::write(&sub, b"old lnk").unwrap();
    let mut outer_json = group_json("Outer", &outer, &[&start, &sub], 2);
    outer_json["path"][start.to_string_lossy().as_ref()]["icon"] = json!(custom.to_string_lossy());
    outer_json["path"][sub.to_string_lossy().as_ref()]["icon"] = json!(foreign.to_string_lossy());
    write_json(&src.groups_file(), &json!({"1": group_json("Inner", &inner, &[], 1), "2": outer_json}));
    std::fs::write(root.join("settings.json"), r#"{"PopupTheme":"Dark","RunAtStartup":false,"UnknownOld":1}"#).unwrap();
    sub
}

#[test]
fn rewrites_start_shortcuts_subgroups_and_icons_into_the_new_data_dir() {
    let _com = ComGuard::new();
    let (srcdir, outside) = (TempDir::new("ag-syn-src"), TempDir::new("ag-syn-out"));
    let sub = synthetic_source(srcdir.path(), outside.path());
    let dest = TempDir::new("ag-syn-dst");
    let ctx = context(dest.path());
    let plan = preview_appgroup(srcdir.path(), &ctx.paths).unwrap();
    assert!(plan.groups.iter().all(|g| g.missing_paths.is_empty()), "{:?}", plan.groups[1].missing_paths);
    let report = apply(&plan, &plan.all_names(), ImportOptions::default(), &ctx).unwrap();
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    let got = GroupStore::load(&ctx.paths.groups_file()).unwrap();
    let outer = &got.groups["2"];
    let keys: Vec<_> = outer.path.keys().cloned().collect();
    assert_eq!(lower(&keys[0]), lower(ctx.paths.start_shortcuts_dir().join("Calc.lnk")));
    assert_eq!(lower(&keys[1]), lower(ctx.paths.groups_dir().join("Inner").join("Inner.lnk")));
    assert!(Path::new(&keys[0]).is_file());
    let custom = outer.path[&keys[0]].icon.clone().unwrap();
    assert_eq!(lower(&custom), lower(ctx.paths.icons_dir().join("custom.png")));
    assert!(Path::new(&custom).is_file());
    assert_eq!(outer.path[&keys[1]].icon.as_deref(), Some(outside.path().join("foreign.png").to_string_lossy().as_ref()));
    assert_eq!(lower(&outer.group_icon), lower(ctx.paths.groups_dir().join("Outer").join("Outer").join("Outer_grid.ico")));
    assert_eq!(outer.extra["futureGroupField"], json!({"nested": [true, null]}));
    let info = read_lnk(Path::new(&keys[1])).unwrap();
    assert_eq!(lower(&info.target), lower(&ctx.exe));
    assert!(sub.exists(), "source must stay untouched");
}

#[test]
fn settings_present_in_both_apps_are_taken_over() {
    let (srcdir, outside) = (TempDir::new("ag-set-src"), TempDir::new("ag-set-out"));
    synthetic_source(srcdir.path(), outside.path());
    let dest = TempDir::new("ag-set-dst");
    let paths = data_paths(dest.path());
    let taken = import_settings(srcdir.path(), &paths).unwrap();
    let mut taken = taken;
    taken.sort();
    assert_eq!(taken, ["PopupTheme", "RunAtStartup"]);
    let saved = read_json(&paths.settings_file());
    assert_eq!(saved["PopupTheme"], "Dark");
    assert_eq!(saved["RunAtStartup"], false);
    assert!(saved.get("UnknownOld").is_none());
    assert_eq!(saved["EnableLaunchAll"], false);
}

#[test]
fn real_appgroup_data_copy_reproduces_every_group_with_working_shortcuts() {
    let _com = ComGuard::new();
    let Some(real) = default_appgroup_dir().filter(|d| d.join("appgroups.json").exists()) else { return };
    let copy = TempDir::new("ag-real-src");
    copy_dir(&real, copy.path());
    let before = std::fs::read(copy.path().join("appgroups.json")).unwrap();
    let original = GroupStore::load(&copy.path().join("appgroups.json")).unwrap();
    let dest = TempDir::new("ag-real-dst");
    let ctx = context(dest.path());
    let plan = preview_appgroup(copy.path(), &ctx.paths).unwrap();
    let report = apply(&plan, &plan.all_names(), ImportOptions::default(), &ctx).unwrap();
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    assert_eq!(std::fs::read(copy.path().join("appgroups.json")).unwrap(), before);
    let got = GroupStore::load(&ctx.paths.groups_file()).unwrap();
    assert_eq!(got.groups.len(), original.groups.len());
    for (key, old) in &original.groups {
        let new = &got.groups[key];
        let name = &old.group_name;
        assert_eq!(&new.group_name, name);
        assert_eq!(new.path.len(), old.path.len());
        assert!(Path::new(&new.group_icon).extension().is_some_and(|e| e == "ico") && Path::new(&new.group_icon).exists(), "{name}");
        assert!(lower(&new.group_icon).starts_with(&lower(dest.path())));
        for data in new.path.values().filter_map(|d| d.icon.as_ref()) {
            assert!(Path::new(data).exists(), "{data}");
        }
        let info = read_lnk(&ctx.paths.groups_dir().join(name).join(format!("{name}.lnk"))).unwrap();
        assert_eq!(lower(&info.target), lower(&ctx.exe));
        assert_eq!(info.args, format!("\"{name}\""));
        assert_eq!(info.description, format!("{name} - AppGroup Shortcut"));
        assert_eq!(lower(&info.icon_path), lower(&new.group_icon));
    }
}
