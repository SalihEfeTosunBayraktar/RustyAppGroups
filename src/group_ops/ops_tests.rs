use std::path::{Path, PathBuf};

use super::dirs::{copy_renamed, hidden_dir};
use super::drop_items::{app_shortcut, resolve_all, resolve_file, safe_file_name, Dropped};
use super::store_ops::{delete_group, duplicate_group, move_in, reorder_groups, unique_copy_name};
use super::OpsContext;
use crate::import::test_util::{data_paths, touch, write_group_files, TempDir};
use crate::model::{Group, GroupStore, PathData};
use crate::shell::com::ComGuard;
use crate::shell::lnk::read_lnk;
use crate::shell::lnk_write::write_group_shortcut;

const NOTEPAD: &str = r"C:\Windows\notepad.exe";
const SUFFIX: &str = " - Copy";

fn ctx(root: &Path) -> OpsContext {
    OpsContext::isolated(data_paths(root), std::env::current_exe().unwrap(), SUFFIX)
}

fn seed(ctx: &OpsContext, names: &[&str]) -> GroupStore {
    let mut store = GroupStore::default();
    for name in names {
        let ico = write_group_files(&ctx.paths, name);
        let mut g = Group::named(name);
        g.group_icon = ico.to_string_lossy().into_owned();
        g.path.insert(NOTEPAD.into(), PathData::default());
        write_group_shortcut(&ctx.paths.groups_dir(), name, &ctx.exe, &ico).unwrap();
        store.add(g);
    }
    store.save(&ctx.paths.groups_file(), ctx.paths.temp_suffix()).unwrap();
    store
}

fn names(ctx: &OpsContext) -> Vec<(String, String)> {
    let store = GroupStore::load(&ctx.paths.groups_file()).unwrap();
    store.groups.iter().map(|(k, g)| (k.clone(), g.group_name.clone())).collect()
}

#[test]
fn delete_removes_json_entry_and_folder() {
    let dir = TempDir::new("ops-del");
    let ctx = ctx(dir.path());
    seed(&ctx, &["A", "B"]);
    assert_eq!(delete_group(&ctx, "1").unwrap(), "A");
    assert_eq!(names(&ctx), vec![("2".to_string(), "B".to_string())]);
    assert!(!ctx.paths.groups_dir().join("A").exists());
    assert!(ctx.paths.groups_dir().join("B").exists());
    assert!(delete_group(&ctx, "9").is_err());
}

#[test]
fn duplicate_copies_folder_icon_and_writes_a_new_shortcut() {
    let _com = ComGuard::new();
    let dir = TempDir::new("ops-dup");
    let ctx = ctx(dir.path());
    seed(&ctx, &["Dev"]);
    let id = duplicate_group(&ctx, "1").unwrap();
    assert_eq!(id, "2");
    let store = GroupStore::load(&ctx.paths.groups_file()).unwrap();
    let copy = &store.groups["2"];
    assert_eq!(copy.group_name, "Dev - Copy");
    let ico = hidden_dir(&ctx.paths.groups_dir(), "Dev - Copy").join("Dev - Copy_grid.ico");
    assert_eq!(PathBuf::from(&copy.group_icon), ico);
    assert!(ico.is_file());
    assert_eq!(copy.path, store.groups["1"].path);
    let info = read_lnk(&ctx.paths.groups_dir().join("Dev - Copy").join("Dev - Copy.lnk")).unwrap();
    assert_eq!(info.args, "\"Dev - Copy\"");
    assert_eq!(duplicate_group(&ctx, "1").unwrap(), "3");
    assert_eq!(names(&ctx)[2].1, "Dev - Copy 2");
}

#[test]
fn unique_copy_name_skips_taken_names_case_insensitively() {
    let mut store = GroupStore::default();
    store.add(Group::named("X"));
    store.add(Group::named("x - copy"));
    assert_eq!(unique_copy_name(&store, "X", SUFFIX), "X - Copy 2");
}

#[test]
fn reorder_moves_and_renumbers_ids() {
    let dir = TempDir::new("ops-move");
    let ctx = ctx(dir.path());
    seed(&ctx, &["A", "B", "C"]);
    assert!(reorder_groups(&ctx, 2, 0).unwrap());
    let got: Vec<_> = names(&ctx);
    assert_eq!(got, vec![("1".into(), "C".into()), ("2".into(), "A".into()), ("3".into(), "B".into())]);
    assert!(!reorder_groups(&ctx, 1, 1).unwrap());
    let mut store = GroupStore::default();
    assert!(!move_in(&mut store, 0, 1));
}

#[test]
fn copy_renamed_renames_nested_entries() {
    let dir = TempDir::new("ops-copy");
    let src = dir.path().join("Old");
    std::fs::create_dir_all(src.join("Old")).unwrap();
    touch(&src.join("Old"), "Old_regular.ico");
    copy_renamed(&src, &dir.path().join("New"), "Old", "New").unwrap();
    assert!(dir.path().join("New").join("New").join("New_regular.ico").is_file());
}

#[test]
fn dropped_group_shortcut_maps_to_our_canonical_group_lnk() {
    let _com = ComGuard::new();
    let dir = TempDir::new("ops-drop");
    let ctx = ctx(dir.path());
    seed(&ctx, &["Sub"]);
    let elsewhere = dir.path().join("Desktop");
    std::fs::create_dir_all(&elsewhere).unwrap();
    let ico = hidden_dir(&ctx.paths.groups_dir(), "Sub").join("Sub_grid.ico");
    let copy = write_group_shortcut(&elsewhere, "Sub", &ctx.exe, &ico).unwrap();
    let canonical = ctx.paths.groups_dir().join("Sub").join("Sub.lnk");
    assert_eq!(resolve_file(&copy, &ctx.paths.groups_dir()), Some(canonical.to_string_lossy().into_owned()));
    assert_eq!(resolve_file(Path::new(NOTEPAD), &ctx.paths.groups_dir()).as_deref(), Some(NOTEPAD));
    assert_eq!(resolve_file(&touch(dir.path(), "a.txt"), &ctx.paths.groups_dir()), None);
}

#[test]
fn apps_folder_items_become_start_app_shortcuts() {
    let _com = ComGuard::new();
    let dir = TempDir::new("ops-app");
    let ctx = ctx(dir.path());
    let start = ctx.paths.start_shortcuts_dir();
    let aumid = "Microsoft.WindowsCalculator_8wekyb3d8bbwe!App";
    let lnk = app_shortcut(&start, aumid, "Calc: Pro").unwrap();
    assert_eq!(lnk.file_name().unwrap().to_string_lossy(), "Calc_ Pro.lnk");
    let info = read_lnk(&lnk).unwrap();
    assert!(info.target.to_lowercase().ends_with("explorer.exe"), "{}", info.target);
    assert_eq!(info.args, format!("shell:AppsFolder\\{aumid}"));
    let dropped = [Dropped::App { aumid: aumid.into(), name: "Calc: Pro".into() }, Dropped::File(NOTEPAD.into()), Dropped::File(NOTEPAD.into())];
    let got = resolve_all(&dropped, &ctx.paths.groups_dir(), &start);
    assert_eq!(got, vec![lnk.to_string_lossy().into_owned(), NOTEPAD.to_string()]);
    assert_eq!(safe_file_name(" .. "), "_");
}

#[test]
fn prune_removes_only_unreferenced_start_shortcuts() {
    let dir = TempDir::new("prune");
    let c = ctx(dir.path());
    let mut store = GroupStore::default();
    let start = c.paths.start_shortcuts_dir();
    std::fs::create_dir_all(&start).unwrap();
    let keep = touch(&start, "Keep.lnk");
    let drop = touch(&start, "Drop.lnk");
    let mut g = Group::named("G");
    g.path.insert(keep.to_string_lossy().into_owned(), PathData::default());
    store.add(g);
    let removed = super::prune::prune_start_shortcuts(&c.paths, &store);
    assert_eq!(removed, vec![drop.clone()]);
    assert!(keep.exists() && !drop.exists());
}
