use std::path::{Path, PathBuf};

use super::screen::MainScreen;
use super::*;
use crate::config::ConfigBundle;
use crate::forms::shot_util::{images_for, save_shot, ShotSpec};
use crate::forms::input::Interaction;
use crate::forms::{AppRequest, Effect, Event, ImportSource, Node, Screen};
use crate::group_ops::{save_group, GroupDraft, IconChoice, OpsContext};
use crate::icons::IconService;
use crate::import::test_util::{data_paths, TempDir};
use crate::model::{Group, PathData, Settings};
use crate::shell::com::ComGuard;

const EXES: [&str; 9] = [
    r"C:\Windows\System32\notepad.exe",
    r"C:\Windows\explorer.exe",
    r"C:\Windows\System32\cmd.exe",
    r"C:\Windows\regedit.exe",
    r"C:\Windows\System32\Taskmgr.exe",
    r"C:\Windows\System32\control.exe",
    r"C:\Windows\System32\charmap.exe",
    r"C:\Windows\System32\mmc.exe",
    r"C:\Windows\System32\mspaint.exe",
];
const SIZE: (f32, f32) = (720.0, 560.0);

fn cfg() -> ConfigBundle {
    ConfigBundle::load_embedded().unwrap()
}

fn screen(root: &Path, appgroup: Option<PathBuf>) -> MainScreen {
    let cfg = cfg();
    let ctx = OpsContext::isolated(data_paths(root), std::env::current_exe().unwrap(), " - Copy");
    MainScreen::new(cfg.locales.en.clone(), cfg.app.clone(), ctx, appgroup)
}

fn seed(root: &Path, groups: &[(&str, usize)]) {
    let ctx = OpsContext::isolated(data_paths(root), std::env::current_exe().unwrap(), " - Copy");
    let icons = IconService::new(cfg().app.icons.clone(), ctx.paths.clone()).unwrap();
    for (name, n) in groups {
        let mut g = Group::named(name);
        EXES.iter().take(*n).for_each(|e| drop(g.path.insert(e.to_string(), PathData::default())));
        save_group(&ctx, &icons, &GroupDraft { group: g, icon: IconChoice::Grid(2), ..GroupDraft::default() }).unwrap();
    }
}

fn names(s: &MainScreen) -> Vec<String> {
    s.body().iter().filter_map(|n| if let Node::Card(c) = n { Some(c.title.clone()) } else { None }).collect()
}

#[test]
fn search_filters_after_the_debounce_timer() {
    let _com = ComGuard::new();
    let dir = TempDir::new("main-search");
    seed(dir.path(), &[("Development", 3), ("Games", 2), ("Office", 1)]);
    let mut s = screen(dir.path(), None);
    let effects = s.handle(Event::Text { id: ID_SEARCH, text: "dev".into() });
    assert_eq!(effects, vec![Effect::Timer { id: TIMER_SEARCH, ms: 250 }]);
    assert_eq!(names(&s).len(), 3);
    s.handle(Event::Timer(TIMER_SEARCH));
    assert_eq!(names(&s), vec!["Development"]);
    s.handle(Event::Text { id: ID_SEARCH, text: "zzz".into() });
    s.handle(Event::Timer(TIMER_SEARCH));
    assert!(matches!(&s.body()[0], Node::Empty { title, .. } if title.contains("zzz")));
}

#[test]
fn row_menu_duplicate_delete_and_reorder_change_the_store() {
    let _com = ComGuard::new();
    let dir = TempDir::new("main-rows");
    seed(dir.path(), &[("A", 2), ("B", 1)]);
    let mut s = screen(dir.path(), None);
    let menu = s.handle(Event::Activate { id: row_id(0, ROW_MENU), option: 0 });
    assert!(matches!(&menu[0], Effect::Menu { tag: TAG_ROW, items, .. } if items.iter().flatten().count() == 3));
    let fx = s.handle(Event::Menu { tag: TAG_ROW, pick: ROW_DUPLICATE });
    assert_eq!(fx, vec![Effect::ReloadImages, Effect::Request(AppRequest::DataChanged)]);
    assert_eq!(names(&s), vec!["A", "B", "A - Copy"]);
    s.handle(Event::Reorder { list: LIST_GROUPS, from: 2, to: 0 });
    assert_eq!(names(&s), vec!["A - Copy", "A", "B"]);
    assert_eq!(s.store().groups.keys().cloned().collect::<Vec<_>>(), vec!["1", "2", "3"]);
    s.handle(Event::Activate { id: row_id(2, ROW_MENU), option: 0 });
    let confirm = s.handle(Event::Menu { tag: TAG_ROW, pick: ROW_DELETE });
    assert!(matches!(&confirm[0], Effect::Confirm { body, .. } if body.contains("\"B\"")));
    s.handle(Event::Confirm { tag: TAG_DELETE, yes: true });
    assert_eq!(names(&s), vec!["A - Copy", "A"]);
    assert!(!data_paths(dir.path()).groups_dir().join("B").exists());
}

#[test]
fn header_has_only_toolbar_without_redundant_title() {
    let dir = TempDir::new("main-header");
    let s = screen(dir.path(), None);
    assert_eq!(s.title(), "RustyAppGroups");
    let header = s.header();
    assert_eq!(header.len(), 1);
    assert!(matches!(header[0], Node::Toolbar(_)));
    assert!(!header.iter().any(|n| matches!(n, Node::Title(_))));
}

#[test]
fn edit_add_drag_out_and_menu_requests() {
    let _com = ComGuard::new();
    let dir = TempDir::new("main-req");
    seed(dir.path(), &[("A", 1)]);
    let mut s = screen(dir.path(), None);
    assert_eq!(s.title(), "RustyAppGroups");
    assert_eq!(s.handle(Event::Activate { id: row_id(0, ROW_EDIT), option: 0 }), vec![Effect::Request(AppRequest::OpenEditor(Some("1".into())))]);
    assert_eq!(s.handle(Event::Activate { id: ID_ADD, option: 0 }), vec![Effect::Request(AppRequest::OpenEditor(None))]);
    let lnk = data_paths(dir.path()).groups_dir().join("A").join("A.lnk");
    assert_eq!(s.handle(Event::DragOut { list: LIST_GROUPS, index: 0 }), vec![Effect::DragOut(lnk)]);
    let settings = MORE_ITEMS.iter().position(|(i, ..)| *i == MoreItem::Settings).unwrap();
    assert_eq!(s.handle(Event::Menu { tag: TAG_MORE, pick: settings }), vec![Effect::Request(AppRequest::OpenSettings)]);
    let path = dir.path().join("b.agz");
    assert_eq!(s.handle(Event::Files { tag: TAG_AGZ, paths: vec![path.clone()] }), vec![Effect::Request(AppRequest::OpenImport(ImportSource::Agz(path)))]);
}

#[test]
fn appgroup_import_is_offered_once_when_the_store_is_empty() {
    let dir = TempDir::new("main-offer");
    let upstream = dir.path().join("AppGroup");
    std::fs::create_dir_all(&upstream).unwrap();
    let mut s = screen(&dir.path().join("data"), Some(upstream.clone()));
    let fx = s.handle(Event::Opened);
    assert!(fx.iter().any(|e| matches!(e, Effect::Confirm { tag: TAG_OFFER, .. })));
    let yes = s.handle(Event::Confirm { tag: TAG_OFFER, yes: true });
    assert_eq!(yes, vec![Effect::Request(AppRequest::OpenImport(ImportSource::AppGroup(upstream.clone())))]);
    let settings = Settings::load(&data_paths(&dir.path().join("data")).settings_file()).unwrap();
    assert_eq!(settings.extra["AppGroupImportOffered"], serde_json::Value::Bool(true));
    let again = screen(&dir.path().join("data"), Some(upstream)).handle(Event::Opened);
    assert!(!again.iter().any(|e| matches!(e, Effect::Confirm { .. })));
}

#[test]
fn file_watcher_reloads_external_changes() {
    let _com = ComGuard::new();
    let dir = TempDir::new("main-watch");
    let mut s = screen(dir.path(), None);
    assert!(names(&s).is_empty());
    std::thread::sleep(std::time::Duration::from_millis(20));
    seed(dir.path(), &[("Later", 1)]);
    assert_eq!(s.handle(Event::Timer(TIMER_WATCH)), vec![Effect::ReloadImages, Effect::Timer { id: TIMER_WATCH, ms: 1000 }]);
    assert_eq!(names(&s), vec!["Later"]);
}

#[test]
fn data_changed_and_reload_emit_reload_images() {
    let dir = TempDir::new("main-reload-images");
    let mut s = screen(dir.path(), None);
    assert_eq!(s.handle(Event::DataChanged), vec![Effect::ReloadImages]);
    assert_eq!(s.handle(Event::Activate { id: ID_RELOAD, option: 0 }), vec![Effect::ReloadImages]);
}

#[test]
fn screenshots_of_the_main_window() {
    let _com = ComGuard::new();
    let cfg = cfg();
    let dir = TempDir::new("main-shots");
    let empty = screen(dir.path(), None);
    let store = images_for(&empty, &cfg, &data_paths(dir.path()), 1.0);
    let shot = |name, s: &MainScreen, dark, inter: Interaction, store| save_shot(s, ShotSpec { name, size: SIZE, dark, scale: 1.0, inter }, store, &cfg);
    shot("q5_main_empty", &empty, false, Interaction::default(), &store);
    seed(dir.path(), &[("Development", 9), ("Games", 2), ("Office tools", 5), ("System", 4)]);
    let mut s = screen(dir.path(), None);
    let store = images_for(&s, &cfg, &data_paths(dir.path()), 1.0);
    let frame = shot("q5_main_groups", &s, false, Interaction::default(), &store);
    let row = frame.body.boxes[1].rect;
    let hover = Interaction { hover: frame.hit(row.center_x(), row.center_y() + frame.viewport.top, 0.0), ..Interaction::default() };
    shot("q5_main_groups_dark", &s, true, hover, &store);
    s.handle(Event::Text { id: ID_SEARCH, text: "o".into() });
    s.handle(Event::Timer(TIMER_SEARCH));
    let focus = Interaction { text: Some(crate::forms::text_edit::TextFocus::at_end(ID_SEARCH, "o")), ..Interaction::default() };
    shot("q5_main_search", &s, false, focus, &store);
}

#[test]
fn a_newer_release_is_one_line_only_when_switched_on() {
    let _com = ComGuard::new();
    let cfg = cfg();
    let dir = TempDir::new("main-update");
    seed(dir.path(), &[("Development", 3), ("Games", 2)]);
    let paths = data_paths(dir.path());
    std::fs::write(paths.root().join(&cfg.app.updates.cache_file), r#"{"checked":1,"latest":"1.0.0"}"#).unwrap();
    let said = |s: &MainScreen| s.body().iter().any(|n| matches!(n, Node::Card(c) if c.title == "Version 1.0.0 is available"));
    assert!(!said(&screen(dir.path(), None)), "off by default");
    let mut settings = Settings::load(&paths.settings_file()).unwrap();
    settings.notify_new_version = true;
    settings.save(&paths.settings_file(), paths.temp_suffix()).unwrap();
    let mut s = screen(dir.path(), None);
    assert!(said(&s));
    let open = s.handle(Event::Activate { id: ID_RELEASE, option: 0 });
    assert_eq!(open, vec![Effect::OpenPath(cfg.app.updates.release_url.clone())]);
    for (name, dark) in [("q44_main_update_light", false), ("q44_main_update_dark", true)] {
        let store = images_for(&s, &cfg, &paths, 1.0);
        save_shot(&s, ShotSpec { name, size: SIZE, dark, scale: 1.0, inter: Interaction::default() }, &store, &cfg);
    }
}
