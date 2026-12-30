use std::path::Path;

use super::screen::SettingsScreen;
use super::*;
use crate::config::ConfigBundle;
use crate::forms::input::Interaction;
use crate::forms::shot_util::{images_for, save_shot, ShotSpec};
use crate::forms::{Control, Effect, Event, Node, Screen};
use crate::import::test_util::{data_paths, TempDir};
use crate::model::Settings;
use crate::shell::com::ComGuard;

fn screen(root: &Path, tr: bool) -> SettingsScreen {
    let cfg = ConfigBundle::load_embedded().unwrap();
    let locale = if tr { cfg.locales.tr.clone() } else { cfg.locales.en.clone() };
    let mut s = SettingsScreen::new(locale, cfg.app.clone(), data_paths(root));
    s.report_dir = Some(root.to_path_buf());
    s
}

fn click(s: &mut SettingsScreen, id: Id) -> Vec<Effect> {
    let shown = s.body().into_iter().chain(s.footer()).any(|n| match n {
        Node::Card(c) => c.controls.iter().any(|c| c.id() == Some(id)),
        Node::Toolbar(controls) => controls.iter().any(|c| c.id() == Some(id)),
        _ => false,
    });
    assert!(shown, "control {id} is not on screen");
    s.handle(Event::Activate { id, option: 0 })
}

fn reports(root: &Path) -> usize {
    std::fs::read_dir(root).unwrap().filter(|e| e.as_ref().unwrap().path().extension().is_some_and(|x| x == "txt")).count()
}

#[test]
fn nothing_is_created_before_the_user_agrees() {
    let dir = TempDir::new("report-ask");
    let mut s = screen(dir.path(), false);
    assert!(click(&mut s, ID_REPORT).is_empty() && s.report_notice.is_some());
    assert!(click(&mut s, ID_REPORT_CANCEL).is_empty() && s.report_notice.is_none());
    click(&mut s, ID_REPORT);
    // Esc closes the view, not the window
    assert!(s.handle(Event::Escape).is_empty() && s.report_notice.is_none());
    assert_eq!(s.handle(Event::Escape), vec![Effect::Close]);
    assert_eq!(reports(dir.path()), 0);

    click(&mut s, ID_REPORT);
    let effects = click(&mut s, ID_REPORT_CREATE);
    assert!(matches!(&effects[..], [Effect::ShowInFolder(p)] if p.is_file()), "{effects:?}");
    assert!(s.report_notice.is_none() && !s.settings().skip_bug_report_notice);
}

#[test]
fn dont_ask_again_is_saved_with_create_and_can_be_undone() {
    let dir = TempDir::new("report-skip");
    let saved = || Settings::load(&data_paths(dir.path()).settings_file()).unwrap().skip_bug_report_notice;
    let mut s = screen(dir.path(), false);
    click(&mut s, ID_REPORT);
    click(&mut s, ID_REPORT_SKIP);
    click(&mut s, ID_REPORT_CANCEL);
    assert!(!saved() && !s.settings().skip_bug_report_notice);

    click(&mut s, ID_REPORT);
    click(&mut s, ID_REPORT_SKIP);
    assert_eq!(click(&mut s, ID_REPORT_CREATE).len(), 2);
    assert!(saved());
    assert!(matches!(&click(&mut s, ID_REPORT)[..], [Effect::ShowInFolder(_)]) && s.report_notice.is_none());

    click(&mut s, ID_REPORT_NOTICE);
    click(&mut s, ID_REPORT_SKIP);
    click(&mut s, ID_REPORT_CREATE);
    assert!(!saved());
}

#[test]
fn a_failed_write_is_shown() {
    let dir = TempDir::new("report-fail");
    let mut s = screen(dir.path(), false);
    s.report_dir = Some(dir.path().join("missing"));
    click(&mut s, ID_REPORT);
    assert!(click(&mut s, ID_REPORT_CREATE).is_empty());
    assert!(matches!(&s.footer()[..], [Node::Note { error: true, .. }]));
}

#[test]
fn screenshots_of_the_bug_report_view() {
    let _com = ComGuard::new();
    let cfg = ConfigBundle::load_embedded().unwrap();
    let dir = TempDir::new("report-shots");
    let [w, h] = cfg.app.forms.settings_size;
    for (name, tr, dark, open, skip) in [("card_tr", true, true, false, false), ("card_skip_tr", true, true, false, true), ("notice_tr", true, true, true, false), ("notice_en", false, false, true, false)] {
        let mut s = screen(dir.path(), tr);
        s.settings.skip_bug_report_notice = skip;
        s.report_notice = open.then_some(false);
        let store = images_for(&s, &cfg, &data_paths(dir.path()), 1.0);
        let name = format!("q50_{name}");
        let spec = |scroll| ShotSpec { name: &name, size: (w, h), dark, scale: 2.0, inter: Interaction { scroll, ..Interaction::default() } };
        let bottom = save_shot(&s, spec(0.0), &store, &cfg).max_scroll();
        assert!(!open || bottom == 0.0, "the whole view fits the window");
        save_shot(&s, spec(bottom), &store, &cfg);
    }
    assert!(matches!(screen(dir.path(), true).report_card(), Node::Card(c) if matches!(c.controls[..], [Control::Button { .. }])));
}
