use std::path::{Path, PathBuf};

use super::customize::rules;
use super::screen::EditorScreen;
use super::*;
use crate::config::ConfigBundle;
use crate::forms::input::Interaction;
use crate::forms::shot_util::{images_for, save_shot, ShotSpec};
use crate::forms::{AppRequest, Effect, Event, Node, Screen};
use crate::group_ops::drop_items::Dropped;
use crate::group_ops::{IconChoice, OpsContext};
use crate::import::test_util::{data_paths, TempDir};
use crate::model::GroupStore;
use crate::shell::com::ComGuard;
use crate::shell::lnk::read_lnk;

const EXES: [&str; 5] = [
    r"C:\Windows\System32\notepad.exe",
    r"C:\Windows\explorer.exe",
    r"C:\Windows\System32\cmd.exe",
    r"C:\Windows\regedit.exe",
    r"C:\Windows\System32\charmap.exe",
];
const SIZE: (f32, f32) = (640.0, 720.0);

fn cfg() -> ConfigBundle {
    ConfigBundle::load_embedded().unwrap()
}

fn editor(root: &Path, id: Option<&str>) -> EditorScreen {
    let cfg = cfg();
    let ctx = OpsContext::isolated(data_paths(root), std::env::current_exe().unwrap(), " - Copy");
    EditorScreen::open(cfg.locales.en.clone(), cfg.app.clone(), ctx, id)
}

fn files(n: usize) -> Vec<Dropped> {
    EXES.iter().take(n).map(|e| Dropped::File(PathBuf::from(e))).collect()
}

fn new_group(root: &Path, name: &str, n: usize) -> EditorScreen {
    let mut e = editor(root, None);
    e.handle(Event::Text { id: ID_NAME, text: name.into() });
    e.handle(Event::Dropped(files(n)));
    e.handle(Event::Activate { id: ID_ICON_KIND, option: 1 });
    e
}

fn store(root: &Path) -> GroupStore {
    GroupStore::load(&data_paths(root).groups_file()).unwrap()
}

#[test]
fn new_group_saves_ico_lnk_and_json() {
    let _com = ComGuard::new();
    let dir = TempDir::new("editor-new");
    let mut e = new_group(dir.path(), "Tools", 5);
    assert_eq!(e.group().group_col, Some(3));
    e.handle(Event::Dropped(files(2)));
    assert_eq!(e.group().path.len(), 5, "duplicates are skipped");
    assert_eq!(e.handle(Event::Activate { id: ID_SAVE, option: 0 }), vec![Effect::Request(AppRequest::DataChanged), Effect::Close]);
    let s = store(dir.path());
    let g = &s.groups["1"];
    assert_eq!((g.group_name.as_str(), g.path.len()), ("Tools", 5));
    assert!(Path::new(&g.group_icon).is_file() && g.group_icon.ends_with("_grid.ico"));
    let lnk = read_lnk(&data_paths(dir.path()).groups_dir().join("Tools").join("Tools.lnk")).unwrap();
    assert!(lnk.args.contains("Tools"));
}

#[test]
fn validation_errors_show_in_the_footer() {
    let _com = ComGuard::new();
    let dir = TempDir::new("editor-invalid");
    let mut e = editor(dir.path(), None);
    assert!(e.handle(Event::Activate { id: ID_SAVE, option: 0 }).is_empty());
    assert!(matches!(&e.footer()[0], Node::Note { text, error: true } if text == "Enter a group name."));
    e.handle(Event::Text { id: ID_NAME, text: "A".into() });
    e.handle(Event::Dropped(files(1)));
    e.handle(Event::Activate { id: ID_SAVE, option: 0 });
    assert!(matches!(&e.footer()[0], Node::Note { error: true, .. }), "no icon chosen");
    e.handle(Event::Activate { id: ID_ICON_KIND, option: 1 });
    e.handle(Event::Text { id: ID_COLUMNS, text: "9".into() });
    e.handle(Event::Activate { id: ID_SAVE, option: 0 });
    assert!(matches!(&e.footer()[0], Node::Note { text, .. } if text.contains("olumn")));
}

#[test]
fn rename_edit_items_and_customize_round_trip() {
    let _com = ComGuard::new();
    let dir = TempDir::new("editor-edit");
    new_group(dir.path(), "Old", 4).try_save().unwrap();
    let mut e = editor(dir.path(), Some("1"));
    assert!(!e.is_new());
    e.handle(Event::Text { id: ID_NAME, text: "New".into() });
    assert!(e.body().iter().any(|n| matches!(n, Node::Note { error: false, .. })), "rename warning");
    e.handle(Event::Reorder { list: LIST_ITEMS, from: 3, to: 0 });
    e.handle(Event::Activate { id: item_id(1, ITEM_REMOVE), option: 0 });
    e.handle(Event::Activate { id: item_id(0, ITEM_EDIT), option: 0 });
    e.handle(Event::Text { id: ID_ITEM_TITLE, text: "Registry".into() });
    e.handle(Event::Text { id: ID_ITEM_ARGS, text: "/m".into() });
    e.handle(Event::Escape);
    e.handle(Event::Activate { id: ID_HEADER, option: 0 });
    e.handle(Event::Activate { id: ID_LAYOUT, option: 1 });
    e.handle(Event::Activate { id: ID_LABELS, option: 0 });
    e.try_save().unwrap();
    let g = &store(dir.path()).groups["1"];
    let first = g.path.get_index(0).unwrap();
    assert_eq!((first.0.as_str(), first.1.tooltip.as_deref(), first.1.args.as_deref()), (EXES[3], Some("Registry"), Some("/m")));
    assert_eq!(g.path.len(), 3);
    assert!(g.group_header && g.layout() == "Card" && g.labels_shown());
    let groups = data_paths(dir.path()).groups_dir();
    assert!(groups.join("New").join("New.lnk").is_file() && !groups.join("Old").exists());
}

#[test]
fn enable_rules_follow_upstream() {
    let dir = TempDir::new("editor-rules");
    let mut e = editor(dir.path(), None);
    e.handle(Event::Dropped(files(1)));
    assert!(!rules(e.group()).header, "one column: no header");
    e.handle(Event::Dropped(files(3)));
    let r = rules(e.group());
    assert!(r.header && !r.header_position && !r.layout && !r.label_options && r.reorder);
    e.handle(Event::Activate { id: ID_HEADER, option: 0 });
    e.handle(Event::Activate { id: ID_SORT, option: 1 });
    let r = rules(e.group());
    assert!(r.header_position && r.layout && !r.reorder);
}

#[test]
fn regular_icon_kind_asks_for_a_file() {
    let dir = TempDir::new("editor-icon");
    let mut e = editor(dir.path(), None);
    e.handle(Event::Activate { id: ID_ICON_KIND, option: 2 });
    assert_eq!(e.icon, IconChoice::Grid(3));
    let fx = e.handle(Event::Activate { id: ID_ICON_KIND, option: 0 });
    assert!(matches!(&fx[0], Effect::OpenFiles { tag: TAG_ICON, multi: false, .. }));
    e.handle(Event::Files { tag: TAG_ICON, paths: vec![PathBuf::from(EXES[0])] });
    assert_eq!(e.icon, IconChoice::Image(PathBuf::from(EXES[0])));
}

fn has_icon_regen(e: &EditorScreen) -> bool {
    e.body().iter().any(|n| match n {
        Node::Card(c) => c.controls.iter().any(|ctrl| ctrl.id() == Some(ID_ICON_REGEN)),
        _ => false,
    })
}

#[test]
fn regen_button_only_shows_for_grid_and_rebuilds_icon() {
    let _com = ComGuard::new();
    let dir = TempDir::new("editor-regen");
    new_group(dir.path(), "Agents", 2).try_save().unwrap();
    let mut e = editor(dir.path(), Some("1"));
    assert!(has_icon_regen(&e));
    let ico = PathBuf::from(&e.group().group_icon);
    let bw = ico.with_file_name("Agents_grid_bw.ico");
    std::fs::write(&bw, b"stale").unwrap();
    let before = std::fs::read(&ico).unwrap();
    let json_before = std::fs::read_to_string(data_paths(dir.path()).groups_file()).unwrap();
    e.handle(Event::Reorder { list: LIST_ITEMS, from: 1, to: 0 });
    let fx = e.handle(Event::Activate { id: ID_ICON_REGEN, option: 0 });
    assert_eq!(fx, vec![Effect::ReloadImages, Effect::Request(AppRequest::DataChanged)]);
    assert!(!bw.exists(), "stale bw sibling should be removed");
    assert_eq!(e.original_icon, e.group().group_icon);
    assert_ne!(std::fs::read(&ico).unwrap(), before, "reordered items change the grid icon");
    assert_eq!(std::fs::read_to_string(data_paths(dir.path()).groups_file()).unwrap(), json_before);
    e.handle(Event::Activate { id: ID_ICON_KIND, option: 2 });
    assert!(e.handle(Event::Activate { id: ID_ICON_REGEN, option: 0 }).is_empty());
    assert!(e.error.is_some(), "grid 3x3 with 2 items reports an error");
    e.handle(Event::Files { tag: TAG_ICON, paths: vec![PathBuf::from(EXES[0])] });
    assert!(!has_icon_regen(&e));
}

#[test]
fn screenshots_of_the_editor() {
    let _com = ComGuard::new();
    let cfg = cfg();
    let dir = TempDir::new("editor-shots");
    let paths = data_paths(dir.path());
    let shot = |name, e: &EditorScreen, dark, inter: Interaction| {
        let store = images_for(e, &cfg, &paths, 1.0);
        save_shot(e, ShotSpec { name, size: SIZE, dark, scale: 1.0, inter }, &store, &cfg)
    };
    shot("q5_editor_new", &editor(dir.path(), None), false, Interaction::default());
    new_group(dir.path(), "Development", 5).try_save().unwrap();
    let mut e = editor(dir.path(), Some("1"));
    shot("q5_editor_existing", &e, false, Interaction::default());
    let frame = shot("q5_editor_existing_dark", &e, true, Interaction::default());
    let scroll = frame.max_scroll();
    shot("q5_editor_customize", &e, false, Interaction { scroll, ..Interaction::default() });
    e.handle(Event::Activate { id: item_id(0, ITEM_EDIT), option: 0 });
    e.handle(Event::Text { id: ID_ITEM_ARGS, text: "--new-window".into() });
    shot("q5_editor_item", &e, false, Interaction::default());
}
