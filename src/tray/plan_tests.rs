use crate::config::TrayConfig;
use super::*;
use crate::config::embedded_app;
use crate::model::{Group, GroupStore};
use std::collections::BTreeMap;

fn cfg() -> &'static TrayConfig {
    &embedded_app().tray
}

fn store() -> GroupStore {
    let mut s = GroupStore::default();
    let mut a = Group::named("Alpha");
    a.show_on_tray = Some(true);
    a.group_icon = r"C:\x\a.ico".into();
    s.groups.insert("2".into(), a);
    s.groups.insert("3".into(), Group::named("Hidden"));
    s
}

#[test]
fn desired_has_main_and_tray_groups_only() {
    let e = desired_entries(&store(), true, "app", cfg());
    assert_eq!(e.len(), 2);
    assert_eq!(e[0].uid, cfg().main_icon_id);
    assert_eq!(e[1].uid, 0x1000 + 2);
    assert_eq!(e[1].icon_path.as_deref(), Some(r"C:\x\a.ico"));
}

#[test]
fn main_icon_follows_setting() {
    assert_eq!(desired_entries(&store(), false, "app", cfg()).len(), 1);
}

#[test]
fn tooltip_is_clamped_by_utf16_units() {
    assert_eq!(clamp_tip(&"a".repeat(300), 127).len(), 127);
    let emoji = "😀".repeat(100);
    assert_eq!(clamp_tip(&emoji, 127).encode_utf16().count(), 126);
}

#[test]
fn diff_adds_modifies_removes() {
    let before = desired_entries(&store(), true, "app", cfg());
    let current: BTreeMap<u32, TrayEntry> = before.iter().cloned().map(|e| (e.uid, e)).collect();
    assert!(diff(&current, &before).is_empty());

    let mut s = store();
    s.groups.get_mut("2").unwrap().group_name = "Renamed".into();
    s.groups.get_mut("3").unwrap().show_on_tray = Some(true);
    s.groups.shift_remove("2");
    s.groups.insert("5".into(), Group { show_on_tray: Some(true), ..Group::named("New") });
    let ops = diff(&current, &desired_entries(&s, true, "app", cfg()));
    assert_eq!(ops.len(), 3);
    assert!(matches!(ops[0], TrayOp::Remove(uid) if uid == 0x1002));
    assert!(ops[1..].iter().all(|o| matches!(o, TrayOp::Add(_))));
}

#[test]
fn uid_maps_back_to_group_id() {
    assert_eq!(group_id_for_uid(0x1000 + 7, cfg()).as_deref(), Some("7"));
    assert_eq!(group_id_for_uid(1, cfg()), None);
}

#[test]
fn menu_commands_map_by_icon_kind() {
    use super::menu::{action_for, group_items, main_items, TrayAction};
    let locale = crate::config::ConfigBundle::load_embedded().unwrap().locales.en;
    assert_eq!(main_items(&locale).len(), 2);
    assert_eq!(group_items(&locale)[1].1, "Launch All");
    assert_eq!(action_for(1, None), Some(TrayAction::ShowMain));
    assert_eq!(action_for(2, None), Some(TrayAction::Exit));
    assert_eq!(action_for(3, Some("4")), Some(TrayAction::EditGroup("4".into())));
    assert_eq!(action_for(4, Some("4")), Some(TrayAction::LaunchAll("4".into())));
    assert_eq!(action_for(3, None), None);
}
