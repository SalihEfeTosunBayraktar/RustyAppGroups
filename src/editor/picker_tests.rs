use std::path::{Path, PathBuf};

use super::screen::EditorScreen;
use super::*;
use crate::config::ConfigBundle;
use crate::forms::input::Interaction;
use crate::forms::shot_util::{images_for, save_shot, ShotSpec};
use crate::forms::{Control, Effect, Event, Node, Screen};
use crate::group_ops::OpsContext;
use crate::import::test_util::{data_paths, TempDir};
use crate::model::{Group, GroupStore, PathData};
use crate::running::RunningApp;
use crate::shell::com::ComGuard;

const NOTEPAD: &str = r"C:\Windows\System32\notepad.exe";
const CHARMAP: &str = r"C:\Windows\System32\charmap.exe";
const CMD: &str = r"C:\Windows\System32\cmd.exe";
const CALC: &str = "Microsoft.WindowsCalculator_8wekyb3d8bbwe!App";
const FRAME: &str = r"C:\Windows\System32\ApplicationFrameHost.exe";

fn cfg() -> ConfigBundle {
    ConfigBundle::load_embedded().unwrap()
}

fn editor(root: &Path, id: Option<&str>) -> EditorScreen {
    let cfg = cfg();
    let ctx = OpsContext::isolated(data_paths(root), std::env::current_exe().unwrap(), " - Copy");
    EditorScreen::open(cfg.locales.en.clone(), cfg.app.clone(), ctx, id)
}

fn app(title: &str, exe: &str, aumid: Option<&str>, packaged: bool) -> RunningApp {
    RunningApp { title: title.into(), exe: exe.into(), aumid: aumid.map(str::to_string), packaged }
}

fn fixtures() -> Vec<RunningApp> {
    vec![
        app("Calculator", FRAME, Some(CALC), true),
        app("Character Map", CHARMAP, None, false),
        app("Command Prompt", CMD, None, false),
        app("notes.txt - Notepad", NOTEPAD, Some("Test.Notepad.Id"), false),
    ]
}

fn cards(e: &EditorScreen) -> Vec<String> {
    e.body().iter().filter_map(|n| if let Node::Card(c) = n { Some(c.title.clone()) } else { None }).collect()
}

fn add_button(e: &EditorScreen) -> (String, bool) {
    let Some(Node::Toolbar(controls)) = e.footer().pop() else { panic!("footer toolbar") };
    controls.iter().find_map(|c| match c {
        Control::Button { id: ID_PICK_ADD, label, enabled, .. } => Some((label.clone(), *enabled)),
        _ => None,
    }).unwrap()
}

#[test]
fn picker_searches_toggles_and_adds_checked_apps_in_list_order() {
    let _com = ComGuard::new();
    let dir = TempDir::new("picker-add");
    let mut e = editor(dir.path(), None);
    assert_eq!(e.open_picker(fixtures()), vec![Effect::Retitle]);
    assert_eq!((e.title().as_str(), cards(&e).len()), ("Add from running apps", 4));
    e.handle(Event::Text { id: ID_PICK_SEARCH, text: "NOTE".into() });
    assert_eq!(cards(&e), ["notes.txt - Notepad"]);
    e.handle(Event::Text { id: ID_PICK_SEARCH, text: "zzz".into() });
    assert!(matches!(&e.body()[0], Node::Empty { .. }));
    e.handle(Event::Text { id: ID_PICK_SEARCH, text: String::new() });
    assert_eq!(add_button(&e), ("Add (0)".to_string(), false));
    for index in [3, 1, 2, 2, 0] {
        e.handle(Event::Activate { id: PICK_BASE + index, option: 0 });
    }
    assert_eq!(add_button(&e), ("Add (3)".to_string(), true));
    e.handle(Event::Activate { id: ID_PICK_ADD, option: 0 });
    assert_eq!(e.page, Page::Main);
    let keys: Vec<&String> = e.group().path.keys().collect();
    let calc_lnk = data_paths(dir.path()).start_shortcuts_dir().join("Calculator.lnk");
    assert_eq!(keys, vec![&calc_lnk.to_string_lossy().into_owned(), &CHARMAP.to_string(), &NOTEPAD.to_string()]);
    assert_eq!(e.group().path[2].identity().and_then(|i| i.aumid).as_deref(), Some("Test.Notepad.Id"));
    assert_eq!(e.group().path[0].identity(), None, "packaged apps are already stable through their AUMID shortcut");
    e.open_picker(fixtures());
    e.handle(Event::Activate { id: PICK_BASE + 3, option: 0 });
    e.handle(Event::Activate { id: ID_PICK_ADD, option: 0 });
    assert_eq!(e.group().path.len(), 3, "an app already in the group is skipped");
}

#[test]
fn escape_and_cancel_leave_the_picker_without_adding() {
    let dir = TempDir::new("picker-cancel");
    let mut e = editor(dir.path(), None);
    e.open_picker(fixtures());
    e.handle(Event::Activate { id: PICK_BASE, option: 0 });
    assert_eq!(e.handle(Event::Escape), vec![Effect::Retitle]);
    assert_eq!((e.page, e.group().path.len()), (Page::Main, 0));
    e.open_picker(Vec::new());
    assert!(matches!(&e.body()[0], Node::Empty { .. }) && e.header().len() == 1, "no search box without apps");
    e.handle(Event::Activate { id: ID_PICK_CANCEL, option: 0 });
    assert_eq!(e.page, Page::Main);
    assert_eq!(e.handle(Event::Escape), vec![Effect::Close]);
}

/// A group whose first item moved to a newer `app-x.y.z` folder and whose second item is gone.
fn seed_moved_group(root: &Path) -> (PathBuf, String) {
    let paths = data_paths(root);
    paths.ensure_dirs().unwrap();
    let apps = root.join("apps").join("Chat");
    std::fs::create_dir_all(apps.join("app-1.0.10")).unwrap();
    let new = apps.join("app-1.0.10").join("Chat.exe");
    std::fs::write(&new, b"x").unwrap();
    let lost = root.join("gone").join("Lost.exe").to_string_lossy().into_owned();
    let mut group = Group::named("Moved");
    group.path.insert(apps.join("app-1.0.9").join("Chat.exe").to_string_lossy().into_owned(), PathData::default());
    group.path.insert(lost.clone(), PathData::default());
    let mut store = GroupStore::default();
    store.add(group);
    store.save(&paths.groups_file(), paths.temp_suffix()).unwrap();
    (new, lost)
}

#[test]
fn editor_follows_moved_items_and_calmly_marks_unresolved_ones() {
    let dir = TempDir::new("picker-heal");
    let (new, lost) = seed_moved_group(dir.path());
    let e = editor(dir.path(), Some("1"));
    let keys: Vec<&String> = e.group().path.keys().collect();
    assert_eq!(keys, vec![&new.to_string_lossy().into_owned(), &lost]);
    let card = e.body().into_iter().find_map(|n| match n {
        Node::Card(c) if c.desc.contains("Lost.exe") => Some(c),
        _ => None,
    }).unwrap();
    assert!(card.dim && card.desc.starts_with("Not found"));
    assert!(!e.body().iter().any(|n| matches!(n, Node::Note { error: true, .. })), "no error styling");
}

#[test]
fn screenshots_of_the_picker() {
    let _com = ComGuard::new();
    let cfg = cfg();
    let dir = TempDir::new("picker-shots");
    let paths = data_paths(dir.path());
    let shot = |name, e: &EditorScreen, dark| {
        let store = images_for(e, &cfg, &paths, 1.0);
        save_shot(e, ShotSpec { name, size: (640.0, 560.0), dark, scale: 1.0, inter: Interaction::default() }, &store, &cfg);
    };
    let mut e = editor(dir.path(), None);
    shot("q15_editor_add_running", &e, false);
    e.open_picker(fixtures());
    e.handle(Event::Activate { id: PICK_BASE + 1, option: 0 });
    e.handle(Event::Activate { id: PICK_BASE + 3, option: 0 });
    shot("q15_picker", &e, false);
    shot("q15_picker_dark", &e, true);
    let heal_dir = TempDir::new("picker-shots-heal");
    seed_moved_group(heal_dir.path());
    shot("q15_editor_missing", &editor(heal_dir.path(), Some("1")), false);
}
