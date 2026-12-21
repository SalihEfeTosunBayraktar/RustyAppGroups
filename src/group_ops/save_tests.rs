use std::path::{Path, PathBuf};

use super::dirs::{hidden_dir, is_hidden};
use super::save::{resolve_id, save_group, GroupDraft, SaveError};
use super::taskbar::{force_update, update_pinned};
use super::{IconChoice, Invalid, OpsContext};
use crate::config::embedded_app;
use crate::icons::{Bgra, IconService};
use crate::import::test_util::{data_paths, TempDir};
use crate::model::{Group, GroupStore, PathData};
use crate::shell::com::ComGuard;
use crate::shell::lnk::read_lnk;
use crate::shell::lnk_write::write_group_shortcut;

const NOTEPAD: &str = r"C:\Windows\notepad.exe";
const REGEDIT: &str = r"C:\Windows\regedit.exe";
const ICON_PX: u32 = 64;

fn setup(tag: &str) -> (TempDir, OpsContext, IconService) {
    let dir = TempDir::new(tag);
    let ctx = OpsContext::isolated(data_paths(dir.path()), std::env::current_exe().unwrap(), " - Copy");
    let icons = IconService::new(embedded_app().icons.clone(), ctx.paths.clone()).unwrap();
    (dir, ctx, icons)
}

fn group(name: &str, items: &[&str]) -> Group {
    let mut g = Group::named(name);
    for item in items {
        g.path.insert(item.to_string(), PathData::default());
    }
    g
}

fn png(icons: &IconService, dir: &Path) -> PathBuf {
    let mut img = Bgra::transparent(ICON_PX, ICON_PX);
    img.data.iter_mut().for_each(|b| *b = 0xC0);
    let file = dir.join("pic.png");
    icons.write_png(&img, &file).unwrap();
    file
}

fn draft(g: Group, icon: IconChoice) -> GroupDraft {
    GroupDraft { id: None, original_name: None, group: g, icon }
}

fn stored(ctx: &OpsContext) -> GroupStore {
    GroupStore::load(&ctx.paths.groups_file()).unwrap()
}

#[test]
fn new_group_from_image_writes_ico_original_lnk_and_json() {
    let _com = ComGuard::new();
    let (dir, ctx, icons) = setup("save-new");
    let pic = png(&icons, dir.path());
    let out = save_group(&ctx, &icons, &draft(group(" Dev ", &[NOTEPAD]), IconChoice::Image(pic))).unwrap();
    let hidden = hidden_dir(&ctx.paths.groups_dir(), "Dev");
    assert_eq!(out.ico, hidden.join("Dev_regular.ico"));
    assert!(out.ico.is_file() && hidden.join("Dev_regular.png").is_file());
    assert!(is_hidden(&hidden));
    let info = read_lnk(&out.lnk).unwrap();
    assert_eq!(info.args, "\"Dev\"");
    assert_eq!(info.description, "Dev - AppGroup Shortcut");
    assert_eq!(PathBuf::from(&info.icon_path), out.ico);
    let store = stored(&ctx);
    assert_eq!(store.groups["1"].group_name, "Dev");
    assert_eq!(PathBuf::from(&store.groups["1"].group_icon), out.ico);
}

#[test]
fn grid_icon_and_exe_icon_are_rendered() {
    let _com = ComGuard::new();
    let (_dir, ctx, icons) = setup("save-grid");
    let out = save_group(&ctx, &icons, &draft(group("G", &[NOTEPAD, REGEDIT]), IconChoice::Grid(2))).unwrap();
    assert!(out.ico.ends_with("G_grid.ico") && out.ico.is_file());
    let out = save_group(&ctx, &icons, &draft(group("E", &[NOTEPAD]), IconChoice::Image(NOTEPAD.into()))).unwrap();
    assert!(out.ico.is_file());
    assert!(hidden_dir(&ctx.paths.groups_dir(), "E").join("E_regular.png").is_file());
}

#[test]
fn validation_rejects_bad_drafts_before_writing() {
    let (_dir, ctx, icons) = setup("save-invalid");
    let err = |d: GroupDraft| match save_group(&ctx, &icons, &d) {
        Err(SaveError::Invalid(i)) => i,
        other => panic!("{other:?}"),
    };
    assert_eq!(err(draft(group("  ", &[]), IconChoice::Grid(2))), Invalid::NameRequired);
    assert_eq!(err(draft(group("a/b", &[]), IconChoice::Grid(2))), Invalid::NameInvalid);
    assert_eq!(err(draft(group("A", &[]), IconChoice::None)), Invalid::IconRequired);
    assert_eq!(err(draft(group("A", &[]), IconChoice::Grid(2))), Invalid::IconRequired);
    assert_eq!(err(draft(group("A", &[NOTEPAD, REGEDIT]), IconChoice::Grid(3))), Invalid::Grid3NeedsItems);
    assert_eq!(Invalid::Grid3NeedsItems.locale_key(), "dialog.grid3_needs_items");
    let locales = &crate::config::ConfigBundle::load_embedded().unwrap().locales;
    assert!(locales.en.get(Invalid::Grid3NeedsItems.locale_key()).is_some());
    assert!(locales.tr.get(Invalid::Grid3NeedsItems.locale_key()).is_some());
    let mut g = group("A", &[NOTEPAD]);
    g.group_col = Some(0);
    assert_eq!(err(draft(g, IconChoice::Grid(2))), Invalid::ColumnsInvalid);
    assert!(!ctx.paths.groups_file().exists());
}

#[test]
fn edit_with_rename_keeps_id_and_removes_the_old_folder() {
    let _com = ComGuard::new();
    let (dir, ctx, icons) = setup("save-rename");
    let pic = png(&icons, dir.path());
    save_group(&ctx, &icons, &draft(group("Old", &[NOTEPAD]), IconChoice::Image(pic))).unwrap();
    save_group(&ctx, &icons, &draft(group("Other", &[NOTEPAD]), IconChoice::Grid(2))).unwrap();
    let existing = stored(&ctx).groups["1"].clone();
    let mut g = existing.clone();
    g.group_name = "New".into();
    let d = GroupDraft { id: Some("1".into()), original_name: Some("Old".into()), icon: IconChoice::from_group_icon(&existing.group_icon), group: g };
    let out = save_group(&ctx, &icons, &d).unwrap();
    assert!(out.renamed && out.id == "1");
    assert!(!ctx.paths.groups_dir().join("Old").exists());
    assert!(hidden_dir(&ctx.paths.groups_dir(), "New").join("New_regular.ico").is_file());
    let names: Vec<_> = stored(&ctx).groups.values().map(|g| g.group_name.clone()).collect();
    assert_eq!(names, vec!["New", "Other"]);
    let dup = GroupDraft { id: None, original_name: None, group: group("other", &[NOTEPAD]), icon: IconChoice::Grid(2) };
    assert!(matches!(save_group(&ctx, &icons, &dup), Err(SaveError::Invalid(Invalid::NameTaken))));
}

#[test]
fn resolve_id_follows_renumbered_ids_by_name() {
    let mut store = GroupStore::default();
    store.add(Group::named("B"));
    store.add(Group::named("A"));
    assert_eq!(resolve_id(&store, Some("1"), Some("A")), Some("2".into()));
    assert_eq!(resolve_id(&store, Some("1"), Some("b")), Some("1".into()));
    assert_eq!(resolve_id(&store, Some("7"), None), None);
    assert_eq!(IconChoice::from_group_icon(r"C:\x\G_grid3.ico"), IconChoice::Grid(3));
    assert_eq!(IconChoice::from_group_icon(r"C:\x\G_grid.ico"), IconChoice::Grid(2));
}

#[test]
fn pinned_shortcut_is_rewritten_for_a_renamed_group() {
    let _com = ComGuard::new();
    let (dir, ctx, _icons) = setup("save-pinned");
    let pinned = dir.path().join("Pinned");
    let icon = dir.path().join("x.ico");
    std::fs::write(&icon, b"x").unwrap();
    let lnk = write_group_shortcut(&pinned, "Old", &ctx.exe, &icon).unwrap();
    assert_eq!(update_pinned(&pinned.join("Old"), "Old", "New", &ctx.exe, &icon), Some(lnk.clone()));
    let info = read_lnk(&lnk).unwrap();
    assert_eq!((info.args.as_str(), info.description.as_str()), ("\"New\"", "New - AppGroup Shortcut"));
    assert_eq!(update_pinned(&pinned.join("Old"), "Missing", "X", &ctx.exe, &icon), None);
}

#[test]
fn force_update_rewrites_every_group_shortcut() {
    let _com = ComGuard::new();
    let (dir, ctx, icons) = setup("save-force");
    let pic = png(&icons, dir.path());
    save_group(&ctx, &icons, &draft(group("A", &[NOTEPAD]), IconChoice::Image(pic))).unwrap();
    let lnk = ctx.paths.groups_dir().join("A").join("A.lnk");
    std::fs::remove_file(&lnk).unwrap();
    assert_eq!(force_update(&ctx, &stored(&ctx)), 1);
    assert_eq!(read_lnk(&lnk).unwrap().args, "\"A\"");
}
