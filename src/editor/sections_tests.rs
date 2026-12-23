use std::path::{Path, PathBuf};

use super::screen::EditorScreen;
use super::sections::section_id;
use super::*;
use crate::config::ConfigBundle;
use crate::forms::input::Interaction;
use crate::forms::shot_util::{images_for, save_shot, ShotSpec};
use crate::forms::{Control, Event, Node, Screen};
use crate::group_ops::drop_items::Dropped;
use crate::group_ops::OpsContext;
use crate::import::test_util::{data_paths, TempDir};
use crate::model::{GroupStore, SectionStyle};
use crate::shell::com::ComGuard;

const EXES: [&str; 5] = [
    r"C:\Windows\System32\notepad.exe",
    r"C:\Windows\explorer.exe",
    r"C:\Windows\System32\cmd.exe",
    r"C:\Windows\regedit.exe",
    r"C:\Windows\System32\charmap.exe",
];

fn editor(root: &Path, id: Option<&str>) -> EditorScreen {
    let cfg = ConfigBundle::load_embedded().unwrap();
    let ctx = OpsContext::isolated(data_paths(root), std::env::current_exe().unwrap(), " - Copy");
    EditorScreen::open(cfg.locales.en.clone(), cfg.app.clone(), ctx, id)
}

/// A new group with five items, two named sections and items 1..=2 in "Work", 3 in "Media".
fn sectioned(root: &Path) -> EditorScreen {
    let mut e = editor(root, None);
    e.handle(Event::Text { id: ID_NAME, text: "Desk".into() });
    e.handle(Event::Dropped(EXES.iter().map(|p| Dropped::File(PathBuf::from(p))).collect()));
    e.handle(Event::Activate { id: ID_ICON_KIND, option: 1 });
    for (i, name) in ["Work", "Media"].iter().enumerate() {
        e.handle(Event::Activate { id: ID_SECTION_ADD, option: 0 });
        e.handle(Event::Text { id: section_id(i, SECTION_NAME), text: (*name).into() });
    }
    for (item, option) in [(1, 1), (2, 1), (3, 2)] {
        e.handle(Event::Activate { id: item_id(item, ITEM_EDIT), option: 0 });
        e.handle(Event::Activate { id: ID_ITEM_SECTION, option });
        e.handle(Event::Escape);
    }
    e
}

fn section_names(e: &EditorScreen) -> Vec<String> {
    e.group().sections().into_iter().map(|s| s.name).collect()
}

#[test]
fn sections_are_added_named_assigned_and_saved() {
    let _com = ComGuard::new();
    let dir = TempDir::new("editor-sections");
    let mut e = sectioned(dir.path());
    assert_eq!(section_names(&e), ["Work", "Media"]);
    e.handle(Event::Activate { id: ID_SECTION_STYLE, option: 1 });
    assert!(e.try_save().is_some());
    let store = GroupStore::load(&data_paths(dir.path()).groups_file()).unwrap();
    let g = &store.groups["1"];
    let list = g.sections();
    let bands: Vec<usize> = EXES.iter().map(|p| g.section_band(&list, p)).collect();
    assert_eq!(bands, [0, 1, 1, 2, 0]);
    assert_eq!(g.section_style(), SectionStyle::Columns);
}

#[test]
fn reorder_and_remove_keep_assignments_consistent() {
    let _com = ComGuard::new();
    let dir = TempDir::new("editor-sections-edit");
    let mut e = sectioned(dir.path());
    e.handle(Event::Reorder { list: LIST_SECTIONS, from: 1, to: 0 });
    assert_eq!(section_names(&e), ["Media", "Work"]);
    let list = e.group().sections();
    assert_eq!(e.group().section_band(&list, EXES[3]), 1, "items follow their section, not its position");
    e.handle(Event::Activate { id: section_id(1, SECTION_REMOVE), option: 0 });
    assert_eq!(section_names(&e), ["Media"]);
    assert!(e.group().path.values().filter_map(|d| d.section()).all(|id| id == list[0].id));
    e.handle(Event::Activate { id: section_id(0, SECTION_REMOVE), option: 0 });
    assert!(e.group().extra.is_empty() && e.group().path.values().all(|d| d.extra.is_empty()), "no keys left behind");
}

#[test]
fn item_page_offers_sections_only_when_the_group_has_some() {
    let _com = ComGuard::new();
    let dir = TempDir::new("editor-sections-item");
    let mut e = editor(dir.path(), None);
    e.handle(Event::Dropped(vec![Dropped::File(PathBuf::from(EXES[0]))]));
    let has_selector = |e: &EditorScreen| {
        e.body().iter().any(|n| matches!(n, Node::Card(c) if c.controls.iter().any(|c| c.id() == Some(ID_ITEM_SECTION))))
    };
    e.handle(Event::Activate { id: item_id(0, ITEM_EDIT), option: 0 });
    assert!(!has_selector(&e));
    e.handle(Event::Escape);
    e.handle(Event::Activate { id: ID_SECTION_ADD, option: 0 });
    e.handle(Event::Activate { id: item_id(0, ITEM_EDIT), option: 0 });
    assert!(has_selector(&e));
    let labels = e.body().iter().find_map(|n| match n {
        Node::Card(c) => c.controls.iter().find_map(|c| match c {
            Control::Segmented { id: ID_ITEM_SECTION, labels, .. } => Some(labels.clone()),
            _ => None,
        }),
        _ => None,
    });
    assert_eq!(labels.unwrap(), ["No section", "Section 1"], "unnamed sections get a calm default label");
}

#[test]
fn unified_pane_keeps_unsectioned_first_collapses_and_sets_color() {
    let _com = ComGuard::new();
    let dir = TempDir::new("editor-sections-unified");
    let mut e = sectioned(dir.path());
    let headers: Vec<bool> = e.body().iter().filter_map(|n| match n {
        Node::Card(c) if c.band_header => Some(c.band == Some((LIST_ITEMS, 0))),
        _ => None,
    }).collect();
    assert_eq!(headers, [true, false, false], "unsectioned band is always first");
    assert!(!e.body().iter().any(|n| matches!(n, Node::Section(t) if t == "Sections")), "no separate Sections pane");

    let item_count = |e: &EditorScreen| e.body().iter().filter(|n| matches!(n, Node::Card(c) if c.band.is_some() && !c.band_header)).count();
    assert_eq!(item_count(&e), 5);
    e.handle(Event::Activate { id: section_id(0, SECTION_TOGGLE), option: 0 });
    assert_eq!(item_count(&e), 3, "collapsing Work hides its 2 items");
    e.handle(Event::Activate { id: ID_SECTION_UNSECTIONED_TOGGLE, option: 0 });
    assert_eq!(item_count(&e), 1, "collapsing unsectioned hides its 2 items");
    e.handle(Event::Activate { id: section_id(0, SECTION_TOGGLE), option: 0 });
    e.handle(Event::Activate { id: ID_SECTION_UNSECTIONED_TOGGLE, option: 0 });
    assert_eq!(item_count(&e), 5);

    e.handle(Event::Activate { id: section_id(0, SECTION_COLOR), option: 0 });
    let has_swatches = e.body().iter().any(|n| matches!(n, Node::Card(c) if c.controls.iter().any(|c| c.id() == Some(ID_SECTION_SWATCHES))));
    assert!(has_swatches, "color dot opens inline swatch picker");
    e.handle(Event::Activate { id: ID_SECTION_SWATCHES, option: 1 });
    let expected = e.section_colors[0].to_ascii_uppercase();
    assert_eq!(e.group().sections()[0].color.as_deref(), Some(expected.as_str()));
    e.handle(Event::Activate { id: ID_SECTION_SWATCHES, option: 0 });
    assert_eq!(e.group().sections()[0].color, None);
}

#[test]
fn saved_group_opens_with_every_band_collapsed() {
    let _com = ComGuard::new();
    let dir = TempDir::new("editor-sections-open-collapsed");
    assert!(sectioned(dir.path()).try_save().is_some());
    let mut e = editor(dir.path(), Some("1"));
    let items = |e: &EditorScreen| e.body().iter().filter(|n| matches!(n, Node::Card(c) if c.band.is_some() && !c.band_header)).count();
    assert_eq!(items(&e), 0, "all bands start collapsed");
    e.handle(Event::Activate { id: section_id(0, SECTION_TOGGLE), option: 0 });
    assert_eq!(items(&e), 2, "expanding Work shows its items");
}

#[test]
fn custom_color_comes_from_the_picker_or_a_typed_code_and_is_saved() {
    let _com = ComGuard::new();
    let dir = TempDir::new("editor-sections-custom-color");
    let mut e = sectioned(dir.path());
    let color = |e: &EditorScreen| e.group().sections()[0].color.clone();
    e.handle(Event::Activate { id: section_id(0, SECTION_COLOR), option: 0 });
    e.handle(Event::Activate { id: ID_SECTION_CUSTOM, option: 0 });
    assert_eq!(color(&e), None, "opening the picker changes nothing");
    e.handle(Event::Pick { id: ID_SECTION_PICKER, part: 1, x: 0.0, y: 0.5 });
    e.handle(Event::Pick { id: ID_SECTION_PICKER, part: 0, x: 1.0, y: 0.0 });
    assert_eq!(color(&e).as_deref(), Some("#FF0000"));
    e.handle(Event::Pick { id: ID_SECTION_PICKER, part: 1, x: 0.5, y: 0.5 });
    e.handle(Event::Pick { id: ID_SECTION_PICKER, part: 0, x: 0.0, y: 1.0 });
    e.handle(Event::Pick { id: ID_SECTION_PICKER, part: 0, x: 1.0, y: 0.0 });
    assert_eq!(color(&e).as_deref(), Some("#00FFFF"), "the hue survives a trip through black");
    e.handle(Event::Text { id: ID_SECTION_HEX, text: "#12ab".into() });
    assert_eq!(color(&e).as_deref(), Some("#00FFFF"), "a half typed code is not applied");
    e.handle(Event::Text { id: ID_SECTION_HEX, text: "12ab9F".into() });
    assert_eq!(color(&e).as_deref(), Some("#12AB9F"));
    assert!(e.try_save().is_some());
    let store = GroupStore::load(&data_paths(dir.path()).groups_file()).unwrap();
    assert_eq!(store.groups["1"].sections()[0].color.as_deref(), Some("#12AB9F"));
}

#[test]
fn moving_items_via_drag_event_adds_to_and_removes_from_sections() {
    let _com = ComGuard::new();
    let dir = TempDir::new("editor-sections-drag");
    let mut e = sectioned(dir.path());
    e.handle(Event::MoveToBand { list: LIST_ITEMS, from: 0, band: 2, slot: 0 });
    let list = e.group().sections();
    assert_eq!(e.group().section_band(&list, EXES[0]), 2);
    let moved = e.group().path.get_index_of(EXES[0]).unwrap();
    e.handle(Event::MoveToBand { list: LIST_ITEMS, from: moved, band: 0, slot: 0 });
    assert_eq!(e.group().section_band(&list, EXES[0]), 0);
}

#[test]
fn screenshots_of_sections_in_the_editor() {
    let _com = ComGuard::new();
    let cfg = ConfigBundle::load_embedded().unwrap();
    let dir = TempDir::new("editor-sections-shots");
    let paths = data_paths(dir.path());
    let shot = |name, e: &EditorScreen, dark, scroll| {
        let store = images_for(e, &cfg, &paths, 1.0);
        let inter = Interaction { scroll, ..Interaction::default() };
        save_shot(e, ShotSpec { name, size: (640.0, 720.0), dark, scale: 1.0, inter }, &store, &cfg)
    };
    let mut e = sectioned(dir.path()).with_section_colors(cfg.theme.forms_light.section_colors.clone());
    e.handle(Event::Activate { id: section_id(0, SECTION_COLOR), option: 0 });
    e.handle(Event::Activate { id: ID_SECTION_SWATCHES, option: 1 });
    e.handle(Event::Activate { id: section_id(1, SECTION_COLOR), option: 0 });
    e.handle(Event::Activate { id: ID_SECTION_SWATCHES, option: 2 });
    e.handle(Event::Activate { id: section_id(0, SECTION_COLOR), option: 0 });
    let frame = shot("q27_editor_unified_light", &e, false, 220.0);
    shot("q27_editor_unified_dark", &e, true, frame.max_scroll().min(220.0));
    e.handle(Event::Activate { id: section_id(0, SECTION_COLOR), option: 0 });
    e.handle(Event::Activate { id: section_id(1, SECTION_TOGGLE), option: 0 });
    shot("q27_editor_collapsed_dark", &e, true, 220.0);
    assert!(e.try_save().is_some());
    let mut opened = editor(dir.path(), Some("1"));
    opened.handle(Event::Activate { id: section_id(1, SECTION_COLOR), option: 0 });
    opened.handle(Event::Activate { id: ID_SECTION_SWATCHES, option: 0 });
    opened.handle(Event::Activate { id: section_id(1, SECTION_COLOR), option: 0 });
    shot("q37_editor_opened_dark", &opened, true, 0.0);
    shot("q37_editor_opened_light", &opened, false, 0.0);
    opened.handle(Event::Activate { id: section_id(1, SECTION_COLOR), option: 0 });
    shot("q37_editor_picker_dark", &opened, true, 0.0);
    opened.handle(Event::Activate { id: ID_SECTION_CUSTOM, option: 0 });
    opened.handle(Event::Pick { id: ID_SECTION_PICKER, part: 1, x: 0.46, y: 0.5 });
    opened.handle(Event::Pick { id: ID_SECTION_PICKER, part: 0, x: 0.7, y: 0.25 });
    shot("q38_picker_dark", &opened, true, 120.0);
    shot("q38_picker_light", &opened, false, 120.0);
    e.handle(Event::Activate { id: item_id(1, ITEM_EDIT), option: 0 });
    shot("q20_editor_item_section", &e, false, 0.0);
}
