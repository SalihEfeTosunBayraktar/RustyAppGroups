use super::drop_items::app_shortcut;
use super::rename_apps::migrate_names;
use crate::import::test_util::{data_paths, TempDir};
use crate::model::{Group, GroupStore, PathData};
use crate::shell::com::ComGuard;

const CLAUDE: &str = "AnthropicPBC.Claude_fnn82j28hfe8t!Claude";
const OTHER: &str = "Other.App_abc!App";

fn name_of(aumid: &str) -> Option<String> {
    (aumid == CLAUDE).then(|| "Claude".to_string())
}

fn keys(store: &GroupStore) -> Vec<String> {
    store.groups.values().flat_map(|g| g.path.keys().cloned()).collect()
}

fn store_with(items: &[(&str, &str)]) -> GroupStore {
    let mut group = Group::named("Agents");
    for (path, tooltip) in items {
        group.path.insert(path.to_string(), PathData { tooltip: Some(tooltip.to_string()), ..PathData::default() });
    }
    let mut store = GroupStore::default();
    store.groups.insert("1".into(), group);
    store
}

#[test]
fn title_named_shortcut_is_renamed_keeping_order_and_item_data_and_is_idempotent() {
    let _com = ComGuard::new();
    let root = TempDir::new("rename-apps");
    let paths = data_paths(root.path());
    let dir = paths.start_shortcuts_dir();
    let before = app_shortcut(&dir, OTHER, "Zed").unwrap();
    let titled = app_shortcut(&dir, CLAUDE, "Rust ile yazilmis WhatsApp alternatifi - Claude").unwrap();
    let after = app_shortcut(&dir, "Third!App", "Third").unwrap();
    let (b, t, a) = (before.to_string_lossy(), titled.to_string_lossy(), after.to_string_lossy());
    let mut store = store_with(&[(&b, "one"), (&t, "two"), (&a, "three")]);

    assert!(migrate_names(&paths, &mut store, &name_of));
    let claude = dir.join("Claude.lnk");
    assert!(claude.is_file() && !titled.exists());
    let items = keys(&store);
    assert_eq!(items, [b.to_string(), claude.to_string_lossy().into_owned(), a.to_string()]);
    assert_eq!(store.groups["1"].path[1].tooltip.as_deref(), Some("two"));
    assert!(!migrate_names(&paths, &mut store, &name_of), "second run changes nothing");
}

#[test]
fn name_clash_with_another_app_gets_a_numbered_file_and_stays_stable() {
    let _com = ComGuard::new();
    let root = TempDir::new("rename-clash");
    let paths = data_paths(root.path());
    let dir = paths.start_shortcuts_dir();
    let other = app_shortcut(&dir, OTHER, "Claude").unwrap();
    let titled = app_shortcut(&dir, CLAUDE, "Some chat - Claude").unwrap();
    let mut store = store_with(&[(&titled.to_string_lossy(), "x")]);

    assert!(migrate_names(&paths, &mut store, &name_of));
    assert!(other.is_file() && dir.join("Claude (2).lnk").is_file() && !titled.exists());
    assert!(!migrate_names(&paths, &mut store, &name_of));
}

#[test]
fn existing_correct_shortcut_is_reused_and_foreign_paths_are_left_alone() {
    let _com = ComGuard::new();
    let root = TempDir::new("rename-reuse");
    let paths = data_paths(root.path());
    let dir = paths.start_shortcuts_dir();
    let good = app_shortcut(&dir, CLAUDE, "Claude").unwrap();
    let titled = app_shortcut(&dir, CLAUDE, "Chat - Claude").unwrap();
    let mut store = store_with(&[(&titled.to_string_lossy(), "x"), (r"C:\Windows\notepad.exe", "n")]);

    assert!(migrate_names(&paths, &mut store, &name_of));
    assert_eq!(keys(&store), [good.to_string_lossy().into_owned(), r"C:\Windows\notepad.exe".to_string()]);
}
