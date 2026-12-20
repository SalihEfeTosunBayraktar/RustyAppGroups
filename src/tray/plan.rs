//! Pure planning of which tray icons should exist and how to get there.

use std::collections::BTreeMap;

use crate::config::TrayConfig;
use crate::model::GroupStore;

/// One tray icon as the shell should show it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrayEntry {
    pub uid: u32,
    pub tip: String,
    /// Group `.ico`; `None` selects the app icon or the stock fallback.
    pub icon_path: Option<String>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum TrayOp {
    Add(TrayEntry),
    Modify(TrayEntry),
    Remove(u32),
}

/// Truncates to at most `max_units` UTF-16 units without splitting a character.
pub fn clamp_tip(text: &str, max_units: usize) -> String {
    let mut used = 0;
    text.chars()
        .take_while(|c| {
            used += c.len_utf16();
            used <= max_units
        })
        .collect()
}

/// Entries wanted for the current data: the main icon (if enabled), then groups with `showOnTray`.
pub fn desired_entries(store: &GroupStore, show_main: bool, app_name: &str, cfg: &TrayConfig) -> Vec<TrayEntry> {
    let mut entries = Vec::new();
    if show_main {
        entries.push(TrayEntry {
            uid: cfg.main_icon_id,
            tip: clamp_tip(app_name, cfg.tooltip_max_utf16),
            icon_path: None,
        });
    }
    for (id, group) in &store.groups {
        let Ok(number) = id.parse::<u32>() else { continue };
        if !group.on_tray() {
            continue;
        }
        let icon_path = (!group.group_icon.is_empty()).then(|| group.group_icon.clone());
        entries.push(TrayEntry {
            uid: cfg.group_icon_id_base + number,
            tip: clamp_tip(&group.group_name, cfg.tooltip_max_utf16),
            icon_path,
        });
    }
    entries
}

/// Operations turning `current` into `desired`.
pub fn diff(current: &BTreeMap<u32, TrayEntry>, desired: &[TrayEntry]) -> Vec<TrayOp> {
    let mut ops: Vec<TrayOp> = current
        .keys()
        .filter(|uid| !desired.iter().any(|d| d.uid == **uid))
        .map(|uid| TrayOp::Remove(*uid))
        .collect();
    for entry in desired {
        match current.get(&entry.uid) {
            None => ops.push(TrayOp::Add(entry.clone())),
            Some(existing) if existing != entry => ops.push(TrayOp::Modify(entry.clone())),
            Some(_) => {}
        }
    }
    ops
}

/// Group id (as in `appgroups.json`) behind a group tray uid.
pub fn group_id_for_uid(uid: u32, cfg: &TrayConfig) -> Option<String> {
    (uid > cfg.group_icon_id_base).then(|| (uid - cfg.group_icon_id_base).to_string())
}
