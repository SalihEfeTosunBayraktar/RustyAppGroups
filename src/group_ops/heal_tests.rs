use std::path::{Path, PathBuf};

use super::heal::{heal_group, is_missing_local, resolve, HealEnv, HealReport};
use super::start_menu::find_by_exe_name;
use super::versioned::{newest_sibling, VersionName};
use crate::import::test_util::TempDir;
use crate::model::{AppIdentity, Group, PathData};
use crate::shell::com::ComGuard;
use crate::shell::lnk_write::{write_lnk, LnkSpec};

fn env(start_menu: &Path) -> HealEnv {
    HealEnv { start_menus: vec![start_menu.to_path_buf()], apps_dir: None, version_depth: 4, scan_depth: 4 }
}

/// A file at `dir\file`, creating folders.
fn put(dir: &Path, file: &str) -> PathBuf {
    std::fs::create_dir_all(dir).unwrap();
    let path = dir.join(file);
    std::fs::write(&path, b"x").unwrap();
    path
}

fn text(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

#[test]
fn version_names_need_a_dotted_number() {
    let v = VersionName::parse("app-1.0.9001").unwrap();
    assert_eq!((v.prefix.as_str(), v.version.as_slice(), v.suffix.as_str()), ("app-", &[1, 0, 9001][..], ""));
    let m = VersionName::parse("Foo.Bar_1.2.3.0_x64__8wekyb3d8bbwe").unwrap();
    assert_eq!((m.prefix.as_str(), m.suffix.as_str()), ("foo.bar_", "_x64__8wekyb3d8bbwe"));
    assert_eq!(VersionName::parse("Win10.App_2.1").unwrap().version, vec![2, 1]);
    assert!(VersionName::parse("Python312").is_none() && VersionName::parse("Discord").is_none());
}

#[test]
fn squirrel_update_picks_the_numerically_newest_app_folder() {
    let dir = TempDir::new("heal-squirrel");
    let root = dir.path().join("Discord");
    for v in ["app-1.0.9", "app-1.0.10"] {
        put(&root.join(v), "Discord.exe");
    }
    put(&root.join("app-1.0.99"), "Other.exe");
    let found = newest_sibling(&root.join("app-1.0.8").join("Discord.exe"), 4).unwrap();
    assert_eq!(found, root.join("app-1.0.10").join("Discord.exe"));
}

#[test]
fn msix_and_program_files_folders_keep_their_suffix_and_inner_path() {
    let dir = TempDir::new("heal-msix");
    let apps = dir.path().join("WindowsApps");
    put(&apps.join("Foo_1.3.0.0_x64__abc").join("app"), "foo.exe");
    put(&apps.join("Foo_9.0.0.0_arm64__abc").join("app"), "foo.exe");
    let old = apps.join("Foo_1.2.3.0_x64__abc").join("app").join("foo.exe");
    assert_eq!(newest_sibling(&old, 4), Some(apps.join("Foo_1.3.0.0_x64__abc").join("app").join("foo.exe")));
    let pf = dir.path().join("Program Files");
    put(&pf.join("Tool 2.3").join("bin"), "tool.exe");
    assert_eq!(newest_sibling(&pf.join("Tool 2.1").join("bin").join("tool.exe"), 4), Some(pf.join("Tool 2.3").join("bin").join("tool.exe")));
    assert_eq!(newest_sibling(&pf.join("Tool 2.1").join("bin").join("tool.exe"), 1), None, "depth limits the walk");
}

#[test]
fn only_missing_drive_paths_are_healed() {
    let dir = TempDir::new("heal-missing");
    assert!(is_missing_local(&text(&dir.path().join("gone.exe"))));
    assert!(!is_missing_local(&text(dir.path())));
    for p in [r"\\server\share\a.exe", "https://example.com", r"shell:AppsFolder\X!App", ""] {
        assert!(!is_missing_local(p), "{p}");
    }
}

fn group_with(paths: &[String]) -> Group {
    let mut g = Group::named("G");
    for (i, p) in paths.iter().enumerate() {
        g.path.insert(p.clone(), PathData { tooltip: Some(format!("t{i}")), ..PathData::default() });
    }
    g
}

#[test]
fn heal_group_replaces_in_place_and_reports_unresolved_items() {
    let dir = TempDir::new("heal-group");
    let root = dir.path().join("App");
    let new = put(&root.join("app-2.0.1"), "App.exe");
    let keep = put(dir.path(), "keep.exe");
    let (old, lost) = (text(&root.join("app-2.0.0").join("App.exe")), text(&dir.path().join("lost").join("lost.exe")));
    let mut g = group_with(&[text(&keep), old, lost.clone()]);
    let report = heal_group(&mut g, &env(&dir.path().join("menu")));
    assert_eq!(report, HealReport { changed: true, missing: vec![lost.clone()] });
    let keys: Vec<&String> = g.path.keys().collect();
    assert_eq!(keys, vec![&text(&keep), &text(&new), &lost]);
    assert_eq!(g.path[1].tooltip.as_deref(), Some("t1"), "item data follows the new path");
    assert!(!heal_group(&mut g, &env(&dir.path().join("menu"))).changed);
}

fn lnk(dir: &Path, name: &str, target: &Path, args: &str) -> PathBuf {
    std::fs::create_dir_all(dir).unwrap();
    let path = dir.join(name);
    write_lnk(&path, &LnkSpec { target: text(target), args: args.into(), ..LnkSpec::default() }).unwrap();
    path
}

#[test]
fn start_menu_shortcuts_find_a_moved_exe_and_launcher_stubs() {
    let _com = ComGuard::new();
    let dir = TempDir::new("heal-lnk");
    let menu = dir.path().join("menu");
    let moved = put(&dir.path().join("NewHome"), "Moved.exe");
    lnk(&menu.join("Vendor"), "Moved.lnk", &moved, "");
    assert_eq!(find_by_exe_name(std::slice::from_ref(&menu), 4, "moved.exe"), Some(moved.clone()));
    let gone = text(&dir.path().join("OldHome").join("Moved.exe"));
    assert_eq!(resolve(&gone, None, &env(&menu)), Some(text(&moved)));
    let update = put(&dir.path().join("Chat"), "Update.exe");
    let stub = lnk(&dir.path().join("stubs"), "Chat.lnk", &update, "--processStart Chat.exe");
    let id = AppIdentity { aumid: None, lnk: Some(text(&stub)) };
    let old = text(&dir.path().join("Chat").join("app-1").join("Chat.exe"));
    assert_eq!(resolve(&old, Some(&id), &env(&menu)), Some(text(&stub)), "the stub shortcut launches the new version");
    assert_eq!(resolve(&old, None, &env(&menu)), None);
}

#[test]
fn saved_groups_are_healed_silently_keeping_other_fields() {
    let dir = TempDir::new("heal-saved");
    let paths = crate::import::test_util::data_paths(&dir.path().join("data"));
    paths.ensure_dirs().unwrap();
    let root = dir.path().join("Discord");
    let new = put(&root.join("app-1.0.9200"), "Discord.exe");
    let old = text(&root.join("app-1.0.9100").join("Discord.exe"));
    let mut g = group_with(std::slice::from_ref(&old));
    g.path[0].extra.insert("future".into(), serde_json::json!(1));
    let mut store = crate::model::GroupStore::default();
    store.add(g);
    store.save(&paths.groups_file(), paths.temp_suffix()).unwrap();
    assert_eq!(super::heal::resolve_for_launch(&old), Some(text(&new)), "launch falls back before the file is healed");
    super::heal::heal_saved(&paths, "g");
    let back = crate::model::GroupStore::load(&paths.groups_file()).unwrap();
    let (path, data) = back.groups["1"].path.get_index(0).unwrap();
    assert_eq!((path.as_str(), data.tooltip.as_deref(), &data.extra["future"]), (text(&new).as_str(), Some("t0"), &serde_json::json!(1)));
}
