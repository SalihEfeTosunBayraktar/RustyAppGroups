use std::path::{Path, PathBuf};

use super::screen::ImportScreen;
use super::*;
use crate::backup::export_backup;
use crate::config::ConfigBundle;
use crate::forms::input::Interaction;
use crate::forms::shot_util::{images_for, save_shot, ShotSpec};
use crate::forms::{AppRequest, Effect, Event, ImportSource, Screen};
use crate::group_ops::{save_group, GroupDraft, IconChoice, OpsContext};
use crate::icons::IconService;
use crate::import::test_util::{context, data_paths, TempDir};
use crate::model::{Group, GroupStore, PathData};
use crate::shell::com::ComGuard;

const EXES: [&str; 3] = [r"C:\Windows\System32\notepad.exe", r"C:\Windows\explorer.exe", r"C:\Windows\System32\cmd.exe"];
const MISSING: &str = r"C:\Nowhere\gone.exe";

fn cfg() -> ConfigBundle {
    ConfigBundle::load_embedded().unwrap()
}

/// A backup with "Work" (all paths present) and "Old" (one missing path).
fn backup(dir: &Path) -> PathBuf {
    let src = dir.join("src");
    let ctx = OpsContext::isolated(data_paths(&src), std::env::current_exe().unwrap(), " - Copy");
    let icons = IconService::new(cfg().app.icons.clone(), ctx.paths.clone()).unwrap();
    for (name, extra) in [("Work", None), ("Old", Some(MISSING))] {
        let mut g = Group::named(name);
        EXES.iter().copied().chain(extra).for_each(|p| drop(g.path.insert(p.to_string(), PathData::default())));
        save_group(&ctx, &icons, &GroupDraft { group: g, icon: IconChoice::Grid(2), ..GroupDraft::default() }).unwrap();
    }
    let file = dir.join("backup.agz");
    export_backup(&ctx.paths, &file).unwrap();
    file
}

fn dialog(dir: &Path, file: PathBuf) -> ImportScreen {
    let cfg = cfg();
    ImportScreen::new(cfg.locales.en.clone(), cfg.app.clone(), context(&dir.join("dst")), ImportSource::Agz(file))
}

#[test]
fn selection_and_missing_path_question() {
    let _com = ComGuard::new();
    let dir = TempDir::new("import-dialog");
    let mut d = dialog(dir.path(), backup(dir.path()));
    assert_eq!(d.plan().groups.len(), 2);
    d.handle(Event::Activate { id: ID_NONE, option: 0 });
    d.handle(Event::Activate { id: ROW_BASE + 1, option: 0 });
    let ask = d.handle(Event::Activate { id: ID_IMPORT, option: 0 });
    assert!(matches!(&ask[0], Effect::Confirm { tag: TAG_MISSING, .. }));
    let done = d.handle(Event::Confirm { tag: TAG_MISSING, yes: true });
    assert_eq!(done, vec![Effect::Request(AppRequest::DataChanged), Effect::Close]);
    let store = GroupStore::load(&data_paths(&dir.path().join("dst")).groups_file()).unwrap();
    let names: Vec<_> = store.groups.values().map(|g| (g.group_name.clone(), g.path.len())).collect();
    assert_eq!(names, vec![("Old".to_string(), 3)], "only the chosen group, missing path dropped");
}

#[test]
fn preview_images_are_removed_with_the_dialog() {
    let _com = ComGuard::new();
    let dir = TempDir::new("import-preview");
    let d = dialog(dir.path(), backup(dir.path()));
    let preview = data_paths(&dir.path().join("dst")).root().join(&cfg().app.forms.preview_dir);
    assert!(preview.is_dir());
    drop(d);
    assert!(!preview.exists());
}

#[test]
fn a_broken_source_shows_the_error() {
    let dir = TempDir::new("import-broken");
    std::fs::write(dir.path().join("bad.agz"), b"not a zip").unwrap();
    let d = dialog(dir.path(), dir.path().join("bad.agz"));
    assert!(d.plan().groups.is_empty());
    assert!(matches!(&d.footer()[0], crate::forms::Node::Note { error: true, .. }));
}

#[test]
fn screenshot_of_the_import_preview() {
    let _com = ComGuard::new();
    let cfg = cfg();
    let dir = TempDir::new("import-shot");
    let mut d = dialog(dir.path(), backup(dir.path()));
    d.handle(Event::Activate { id: ROW_BASE + 1, option: 0 });
    let store = images_for(&d, &cfg, &data_paths(dir.path()), 1.0);
    for (dark, name) in [(false, "q5_import_preview"), (true, "q5_import_preview_dark")] {
        save_shot(&d, ShotSpec { name, size: (600.0, 420.0), dark, scale: 1.0, inter: Interaction::default() }, &store, &cfg);
    }
}
