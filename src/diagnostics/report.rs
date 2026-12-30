//! Builds and writes the report. Its text is English, for the developers.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use super::event_log::{item_kind, recent_events};
use super::scrub::{scrub, Private};
use super::system::{displays, is_admin, local_time, windows_version, LocalTime};
use crate::group_ops::heal::is_missing_local;
use crate::model::{Group, GroupStore, Settings};
use crate::paths::DataPaths;
use crate::AppError;

const VERSION: &str = env!("CARGO_PKG_VERSION");
/// The line ending every Notepad version reads.
const LINE_END: &str = "\r\n";

pub(super) struct ReportInput<'a> {
    pub(super) app_name: &'a str,
    pub(super) now: LocalTime,
    pub(super) settings: &'a Settings,
    pub(super) store: &'a Result<GroupStore, AppError>,
    pub(super) events: Vec<String>,
}

/// Writes the report into `dir` and returns its path.
pub fn create_report(dir: &Path, app_name: &str, paths: &DataPaths, settings: &Settings) -> Result<PathBuf, AppError> {
    let store = GroupStore::load(&paths.groups_file());
    let own_files = [paths.groups_file(), paths.settings_file(), paths.icon_cache_file()];
    let private = Private {
        names: store.as_ref().map(private_names).unwrap_or_default(),
        own_files: own_files.iter().filter_map(|p| Some(p.file_name()?.to_string_lossy().into_owned())).collect(),
    };
    let input = ReportInput { app_name, now: local_time(), settings, store: &store, events: recent_events() };
    let path = dir.join(format!("{app_name}-{}.txt", input.now.stamp()));
    std::fs::write(&path, build_report(&input, &private.add_env())).map_err(|e| AppError::Storage(format!("write {}: {e}", path.display())))?;
    Ok(path)
}

/// Everything the user named, plus the file names of the items.
pub(super) fn private_names(store: &GroupStore) -> Vec<String> {
    let group_names = |g: &Group| {
        let items = g.path.iter().flat_map(|(path, data)| [Path::new(path).file_stem().map(|s| s.to_string_lossy().into_owned()), data.tooltip.clone()]);
        std::iter::once(g.group_name.clone()).chain(g.sections().into_iter().map(|s| s.name)).chain(items.flatten()).collect::<Vec<_>>()
    };
    store.groups.values().flat_map(group_names).collect()
}

/// Only the events and the storage error are free text, so only they are scrubbed; the rest holds no names.
pub(super) fn build_report(input: &ReportInput, private: &Private) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "{} {VERSION} bug report", input.app_name);
    let _ = writeln!(out, "created: {} {}", input.now.date(), input.now.clock());
    let _ = writeln!(out, "windows: {}", windows_version());
    let _ = writeln!(out, "running as administrator: {}", is_admin());
    let _ = writeln!(out, "settings: {}", settings_line(input.settings));
    out.push_str("\n[displays]\n");
    push_lines(&mut out, displays());
    out.push_str("\n[groups]\n");
    match input.store {
        Ok(store) => push_lines(&mut out, store.groups.values().enumerate().map(|(i, g)| format!("group {}: {}", i + 1, group_line(g)))),
        Err(e) => push_lines(&mut out, [scrub(&e.to_string(), private)]),
    }
    out.push_str("\n[recent events, oldest first]\n");
    push_lines(&mut out, input.events.iter().map(|e| scrub(e, private)));
    out.lines().map(|line| format!("{line}{LINE_END}")).collect()
}

fn push_lines(out: &mut String, lines: impl IntoIterator<Item = String>) {
    for line in lines {
        out.push_str(&line);
        out.push('\n');
    }
}

fn settings_line(s: &Settings) -> String {
    format!(
        "language {}, app theme {}, popup theme {}, accent {}, tray icon {}, run at startup {}, window animation {}, content animation {}, launch all {}, hover preview {}, taskbar peek {}, version notice {}",
        s.language, s.app_theme, s.popup_theme, s.popup_accent_background, s.show_system_tray_icon, s.run_at_startup, s.enable_window_slide_animation,
        s.enable_content_slide_animation, s.enable_launch_all, s.enable_item_hover_preview, s.enable_taskbar_peek, s.notify_new_version,
    )
}

fn group_line(g: &Group) -> String {
    let mut kinds: BTreeMap<&str, usize> = BTreeMap::new();
    g.path.keys().for_each(|p| *kinds.entry(item_kind(p)).or_default() += 1);
    let kinds: Vec<String> = kinds.iter().map(|(kind, n)| format!("{kind} {n}")).collect();
    format!(
        "{} items ({}), missing {}, columns {}, layout {}, header {}, labels {}, sort {}, sections {} ({:?}), tray {}, shortcut key {}",
        g.path.len(), kinds.join(", "), g.path.keys().filter(|p| is_missing_local(p)).count(), g.columns(), g.layout(), g.group_header, g.labels_shown(),
        g.sort_mode(), g.sections().len(), g.section_style(), g.on_tray(), g.shortcut().is_some(),
    )
}
