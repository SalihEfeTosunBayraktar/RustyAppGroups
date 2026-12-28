//! The shortcut row, driven by events; no real hot key is registered.

use std::path::Path;

use super::*;
use crate::config::ConfigBundle;
use crate::forms::input::Interaction;
use crate::forms::shot_util::{images_for, save_shot, ShotSpec};
use crate::forms::{AppRequest, Effect, Event, Node, Screen};
use crate::group_ops::OpsContext;
use crate::import::test_util::{data_paths, TempDir};
use crate::model::{Group, GroupStore, Shortcut};
use crate::shell::com::ComGuard;

fn key(text: &str) -> Shortcut {
    Shortcut::parse(text).unwrap()
}

fn plain(vk: u16) -> Shortcut {
    Shortcut { vk, ..Shortcut::default() }
}

/// Group 1 "Work" holds Ctrl+Alt+1, group 2 "Games" has none.
fn editor(root: &Path, is_free: fn(Shortcut) -> bool) -> EditorScreen {
    let paths = data_paths(root);
    let mut store = GroupStore::default();
    let mut work = Group::named("Work");
    work.set_shortcut(Some(key("Ctrl+Alt+1")));
    store.add(work);
    store.add(Group::named("Games"));
    paths.ensure_dirs().unwrap();
    store.save(&paths.groups_file(), paths.temp_suffix()).unwrap();
    let cfg = ConfigBundle::load_embedded().unwrap();
    let ctx = OpsContext::isolated(paths, std::env::current_exe().unwrap(), " - Copy");
    let mut editor = EditorScreen::open(cfg.locales.en.clone(), cfg.app.clone(), ctx, Some("2"));
    editor.shortcut.is_free = is_free;
    editor
}

fn pause(on: bool) -> Vec<Effect> {
    vec![Effect::Request(AppRequest::PauseHotkeys(on))]
}

fn start(e: &mut EditorScreen) {
    assert_eq!(e.handle(Event::Activate { id: ID_SHORTCUT, option: 0 }), pause(true));
    assert!(e.records_keys());
}

fn problem(e: &EditorScreen) -> String {
    let notes = e.body().into_iter().filter_map(|n| match n {
        Node::Note { text, error: true } => Some(text),
        _ => None,
    });
    notes.collect::<Vec<_>>().join(" ")
}

#[test]
fn records_a_combination_and_clears_it() {
    let dir = TempDir::new("editor-shortcut");
    let mut e = editor(dir.path(), |_| true);
    assert!(!e.records_keys());
    start(&mut e);
    assert_eq!(e.handle(Event::Keys(key("Ctrl+Alt+2"))), pause(false));
    assert_eq!(e.group().shortcut(), Some(key("Ctrl+Alt+2")));
    assert!(!e.records_keys());
    assert!(e.handle(Event::Keys(key("Ctrl+Alt+3"))).is_empty(), "keys are ignored when not recording");
    e.handle(Event::Activate { id: ID_SHORTCUT_CLEAR, option: 0 });
    assert_eq!(e.group().shortcut(), None);
    start(&mut e);
    e.handle(Event::Keys(key("Ctrl+Alt+2")));
    start(&mut e);
    e.handle(Event::Keys(plain(0x08)));
    assert_eq!(e.group().shortcut(), None, "Backspace clears");
}

#[test]
fn refuses_what_cannot_work_and_keeps_recording() {
    let dir = TempDir::new("editor-shortcut-refuse");
    let mut e = editor(dir.path(), |s| s.vk != u16::from(b'9'));
    start(&mut e);
    for (keys, said) in [
        (plain(u16::from(b'A')), "Use Ctrl, Alt or Win"),
        (Shortcut { shift: true, ..plain(u16::from(b'A')) }, "Use Ctrl, Alt or Win"),
        (key("Ctrl+Alt+1"), "“Work” already uses Ctrl+Alt+1"),
        (key("Ctrl+Alt+9"), "Another program already uses Ctrl+Alt+9"),
    ] {
        assert!(e.handle(Event::Keys(keys)).is_empty());
        assert!(problem(&e).contains(said), "{}", problem(&e));
        assert!(e.records_keys() && e.group().shortcut().is_none());
    }
    assert_eq!(e.handle(Event::Keys(plain(0x1B))), pause(false), "Esc ends without closing");
    assert!(!e.records_keys() && problem(&e).is_empty());
}

#[test]
fn leaving_the_row_ends_the_recording() {
    let dir = TempDir::new("editor-shortcut-leave");
    let mut e = editor(dir.path(), |_| true);
    start(&mut e);
    assert_eq!(e.handle(Event::Escape), pause(false), "focus lost: the window is not closed");
    start(&mut e);
    let effects = e.handle(Event::Activate { id: ID_HEADER, option: 0 });
    assert_eq!(effects, pause(false));
}

#[test]
fn a_key_the_resident_could_not_register_is_reported() {
    let dir = TempDir::new("editor-shortcut-refused");
    let mut e = editor(dir.path(), |_| true);
    start(&mut e);
    e.handle(Event::Keys(key("Ctrl+Alt+2")));
    let e = e.with_refused_shortcuts(&[key("Ctrl+Alt+2")]);
    assert!(problem(&e).contains("Another program already uses Ctrl+Alt+2"));
}

#[test]
fn screenshots_of_the_shortcut_row() {
    let _com = ComGuard::new();
    let cfg = ConfigBundle::load_embedded().unwrap();
    let dir = TempDir::new("editor-shortcut-shots");
    let paths = data_paths(dir.path());
    let shot = |name, e: &EditorScreen, dark| {
        let store = images_for(e, &cfg, &paths, 1.0);
        let spec = |inter| ShotSpec { name, size: (680.0, 720.0), dark, scale: 1.0, inter };
        let scroll = save_shot(e, spec(Interaction::default()), &store, &cfg).max_scroll();
        save_shot(e, spec(Interaction { scroll, ..Interaction::default() }), &store, &cfg);
    };
    let mut e = editor(dir.path(), |_| true);
    start(&mut e);
    e.handle(Event::Keys(key("Ctrl+Alt+2")));
    shot("q43_editor_shortcut_light", &e, false);
    shot("q43_editor_shortcut_dark", &e, true);
    start(&mut e);
    e.handle(Event::Keys(key("Ctrl+Alt+1")));
    shot("q43_editor_recording_light", &e, false);
    shot("q43_editor_recording_dark", &e, true);
}
