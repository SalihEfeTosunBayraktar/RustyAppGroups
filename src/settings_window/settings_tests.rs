use std::path::Path;

use super::screen::SettingsScreen;
use super::*;
use crate::config::ConfigBundle;
use crate::forms::input::Interaction;
use crate::forms::shot_util::{images_for, save_shot, ShotSpec};
use crate::forms::{AppRequest, Effect, Event, Screen};
use crate::import::test_util::{data_paths, TempDir};
use crate::model::Settings;
use crate::shell::com::ComGuard;

const SIZE: (f32, f32) = (640.0, 640.0);

fn screen(root: &Path, tr: bool) -> SettingsScreen {
    let cfg = ConfigBundle::load_embedded().unwrap();
    let locale = if tr { cfg.locales.tr.clone() } else { cfg.locales.en.clone() };
    SettingsScreen::new(locale, cfg.app.clone(), data_paths(root))
}

#[test]
fn every_change_is_saved_immediately() {
    let dir = TempDir::new("settings-save");
    let mut s = screen(dir.path(), false);
    let changed = vec![Effect::Request(AppRequest::SettingsChanged)];
    assert_eq!(s.handle(Event::Activate { id: ID_STARTUP, option: 0 }), changed);
    s.handle(Event::Activate { id: ID_LANGUAGE, option: 2 });
    s.handle(Event::Activate { id: ID_APP_THEME, option: 2 });
    s.handle(Event::Activate { id: ID_POPUP_THEME, option: 2 });
    let saved = Settings::load(&data_paths(dir.path()).settings_file()).unwrap();
    assert!(!saved.run_at_startup);
    assert_eq!((saved.language.as_str(), saved.app_theme.as_str(), saved.popup_theme.as_str()), ("tr", "Dark", "Dark"));
    assert_eq!(&saved, s.settings());
}

#[test]
fn about_links_open_upstream_and_notice() {
    let dir = TempDir::new("settings-about");
    let mut s = screen(dir.path(), false);
    assert_eq!(s.handle(Event::Activate { id: ID_UPSTREAM, option: 0 }), vec![Effect::OpenPath("https://github.com/iandiv/AppGroup".into())]);
    std::fs::create_dir_all(dir.path()).unwrap();
    let fx = s.handle(Event::Activate { id: ID_NOTICE, option: 0 });
    let Effect::OpenPath(path) = &fx[0] else { panic!("{fx:?}") };
    let text = std::fs::read_to_string(path).unwrap();
    assert!(text.contains("RustyAppGroups") && text.contains("IanDiv") && text.contains("MIT License"));
    let has_about = s.body().iter().any(|n| matches!(n, crate::forms::Node::Card(c) if c.title.starts_with("RustyAppGroups ")));
    assert!(has_about);
}

#[test]
fn screenshots_of_the_settings_window() {
    let _com = ComGuard::new();
    let cfg = ConfigBundle::load_embedded().unwrap();
    let dir = TempDir::new("settings-shots");
    for (tr, dark, suffix) in [(false, false, "light"), (false, true, "dark"), (true, false, "tr")] {
        let s = screen(dir.path(), tr);
        let store = images_for(&s, &cfg, &data_paths(dir.path()), 1.0);
        let top = format!("q5_settings_general_{suffix}");
        let frame = save_shot(&s, ShotSpec { name: &top, size: SIZE, dark, scale: 1.0, inter: Interaction::default() }, &store, &cfg);
        let bottom = format!("q5_settings_about_{suffix}");
        let inter = Interaction { scroll: frame.max_scroll(), ..Interaction::default() };
        save_shot(&s, ShotSpec { name: &bottom, size: SIZE, dark, scale: 1.0, inter }, &store, &cfg);
    }
}

#[test]
fn hover_preview_and_taskbar_peek_toggles_default_off_and_save() {
    let dir = TempDir::new("settings-hover");
    let mut s = screen(dir.path(), true);
    assert!(!s.settings().enable_item_hover_preview && !s.settings().enable_taskbar_peek);
    let titles: Vec<String> = s.body().iter().filter_map(|n| match n { crate::forms::Node::Card(c) => Some(c.title.clone()), _ => None }).collect();
    assert!(titles.iter().any(|t| t == "Öğe üzerine gelince pencere küçük resimleri"));
    assert!(titles.iter().any(|t| t == "Görev çubuğunda üzerine gelince grubu göster"));
    let changed = vec![Effect::Request(AppRequest::SettingsChanged)];
    assert_eq!(s.handle(Event::Activate { id: ID_HOVER_PREVIEW, option: 0 }), changed);
    assert_eq!(s.handle(Event::Activate { id: ID_TASKBAR_PEEK, option: 0 }), changed);
    let saved = Settings::load(&data_paths(dir.path()).settings_file()).unwrap();
    assert!(saved.enable_item_hover_preview && saved.enable_taskbar_peek);
    let text = std::fs::read_to_string(data_paths(dir.path()).settings_file()).unwrap();
    assert!(text.contains("\"EnableItemHoverPreview\": true") && text.contains("\"EnableTaskbarPeek\": true"));
}

#[test]
fn the_version_notice_is_a_setting_with_its_line_in_about() {
    let _com = ComGuard::new();
    let dir = TempDir::new("settings-update");
    let cfg = ConfigBundle::load_embedded().unwrap();
    let paths = data_paths(dir.path());
    std::fs::create_dir_all(paths.root()).unwrap();
    std::fs::write(paths.root().join(&cfg.app.updates.cache_file), r#"{"checked":1,"latest":"99.0.0"}"#).unwrap();
    let mut s = screen(dir.path(), false);
    let line = |s: &SettingsScreen| s.body().iter().any(|n| matches!(n, crate::forms::Node::Link { id: ID_RELEASE, .. }));
    assert!(!s.settings().notify_new_version && !line(&s));
    assert_eq!(s.handle(Event::Activate { id: ID_NOTIFY_VERSION, option: 0 }), vec![Effect::Request(AppRequest::SettingsChanged)]);
    assert!(Settings::load(&paths.settings_file()).unwrap().notify_new_version && line(&s));
    for (name, dark) in [("q44_settings_light", false), ("q44_settings_dark", true)] {
        let store = images_for(&s, &cfg, &paths, 1.0);
        save_shot(&s, ShotSpec { name, size: SIZE, dark, scale: 1.0, inter: Interaction::default() }, &store, &cfg);
        let about = format!("{name}_about");
        let frame = save_shot(&s, ShotSpec { name: &about, size: SIZE, dark, scale: 1.0, inter: Interaction::default() }, &store, &cfg);
        let inter = Interaction { scroll: frame.max_scroll(), ..Interaction::default() };
        save_shot(&s, ShotSpec { name: &about, size: SIZE, dark, scale: 1.0, inter }, &store, &cfg);
    }
}
