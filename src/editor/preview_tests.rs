use std::path::{Path, PathBuf};

use super::screen::EditorScreen;
use super::*;
use crate::config::{ConfigBundle, Locale};
use crate::forms::{Card, Effect, Event, Leading, Node, Screen};
use crate::group_ops::drop_items::Dropped;
use crate::group_ops::OpsContext;
use crate::import::test_util::{data_paths, TempDir};
use crate::shell::com::ComGuard;

const EXES: [&str; 3] = [
    r"C:\Windows\System32\notepad.exe",
    r"C:\Windows\explorer.exe",
    r"C:\Windows\System32\cmd.exe",
];

fn cfg() -> ConfigBundle {
    ConfigBundle::load_embedded().unwrap()
}

fn editor_with_locale(root: &Path, locale: Locale) -> EditorScreen {
    let cfg = cfg();
    let ctx = OpsContext::isolated(data_paths(root), std::env::current_exe().unwrap(), " - Copy");
    EditorScreen::open(locale, cfg.app.clone(), ctx, None)
}

fn files(n: usize) -> Vec<Dropped> {
    EXES.iter().take(n).map(|e| Dropped::File(PathBuf::from(e))).collect()
}

fn icon_leading(e: &EditorScreen) -> Option<Leading> {
    let title = e.t("editor.icon");
    e.body().into_iter().find_map(|n| match n {
        Node::Card(Card { title: t, leading, .. }) if t == title => leading,
        _ => None,
    })
}

#[test]
fn switching_to_grid2_auto_generates_and_updates_live_preview() {
    let _com = ComGuard::new();
    let dir = TempDir::new("editor-preview-live");
    let mut e = editor_with_locale(dir.path(), cfg().locales.en.clone());
    e.handle(Event::Dropped(files(2)));
    e.handle(Event::Files { tag: TAG_ICON, paths: vec![PathBuf::from(EXES[0])] });
    assert!(e.preview_path.is_none());

    let fx = e.handle(Event::Activate { id: ID_ICON_KIND, option: 1 });
    assert_eq!(fx, vec![Effect::ReloadImages]);
    let first = e.preview_path.clone().expect("preview PNG generated");
    assert!(first.is_file());
    let first_bytes = std::fs::read(&first).unwrap();
    let expected = first.to_string_lossy().into_owned();
    assert!(matches!(icon_leading(&e), Some(Leading::Image(k)) if k.path == expected && k.custom.as_deref() == Some(expected.as_str())));

    let fx = e.handle(Event::Reorder { list: LIST_ITEMS, from: 1, to: 0 });
    assert_eq!(fx, vec![Effect::ReloadImages]);
    let second = e.preview_path.clone().expect("reordered preview PNG");
    assert_ne!(second, first);
    assert!(!first.exists(), "previous temp preview should be deleted");
    assert_ne!(std::fs::read(&second).unwrap(), first_bytes);

    let fx = e.handle(Event::Dropped(vec![Dropped::File(PathBuf::from(EXES[2]))]));
    assert_eq!(fx, vec![Effect::ReloadImages]);
    let third = e.preview_path.clone().expect("added-item preview PNG");
    assert!(!second.exists());
    assert!(third.is_file());

    let fx = e.handle(Event::Activate { id: item_id(2, ITEM_REMOVE), option: 0 });
    assert_eq!(fx, vec![Effect::ReloadImages]);
    let fourth = e.preview_path.clone().expect("removed-item preview PNG");
    assert!(!third.exists());
    assert!(fourth.is_file());

    drop(e);
    assert!(!fourth.exists(), "Drop must delete the temp preview file");
}

#[test]
fn grid3_with_two_items_clears_preview_and_shows_clear_error() {
    let _com = ComGuard::new();
    let dir = TempDir::new("editor-preview-grid3");
    let bundle = cfg();
    for (locale, expected) in [
        (bundle.locales.en.clone(), "Grid 3x3 needs at least 9 items."),
        (bundle.locales.tr.clone(), "3x3 ızgara için en az 9 öğe gerekir."),
    ] {
        let mut e = editor_with_locale(dir.path(), locale);
        e.handle(Event::Dropped(files(2)));
        e.handle(Event::Activate { id: ID_ICON_KIND, option: 1 });
        let preview = e.preview_path.clone().expect("grid2 preview");
        assert!(preview.is_file());

        let fx = e.handle(Event::Activate { id: ID_ICON_KIND, option: 2 });
        assert!(fx.is_empty());
        assert!(e.preview_path.is_none());
        assert!(!preview.exists(), "grid3 error must clear old preview");
        assert_eq!(e.error.as_deref(), Some(expected));
        assert!(matches!(icon_leading(&e), Some(Leading::Glyph(_))));
    }
}
