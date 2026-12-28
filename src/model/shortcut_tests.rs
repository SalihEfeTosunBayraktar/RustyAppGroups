use super::{Group, GroupStore, Shortcut};

fn key(text: &str) -> Shortcut {
    Shortcut::parse(text).unwrap()
}

#[test]
fn text_round_trips_in_a_fixed_modifier_order() {
    for text in ["Ctrl+Alt+1", "Win+Z", "Ctrl+Alt+Shift+Win+F24", "Alt+Num3", "Ctrl+Space", "Ctrl+VK186"] {
        assert_eq!(key(text).to_string(), text);
    }
    assert_eq!(key("alt + CTRL + a").to_string(), "Ctrl+Alt+A");
}

#[test]
fn a_shortcut_needs_ctrl_alt_or_win_and_a_real_key() {
    for text in ["", "A", "Shift+A", "Ctrl", "Ctrl+Alt", "Hyper+A", "Ctrl+F25", "Ctrl+VK16", "Ctrl+??"] {
        assert_eq!(Shortcut::parse(text), None, "{text:?}");
    }
}

#[test]
fn stored_beside_unknown_fields_and_removed_without_a_trace() {
    let source = r#"{"1":{"groupName":"A","path":{},"future":7}}"#;
    let store = GroupStore::from_json_str(source).unwrap();
    let plain = store.to_json_string().unwrap();
    let mut with = store.clone();
    with.groups["1"].set_shortcut(Some(key("Ctrl+Alt+1")));
    let text = with.to_json_string().unwrap();
    assert!(text.contains(r#""shortcut": "Ctrl+Alt+1""#) && text.contains(r#""future": 7"#));
    let back = GroupStore::from_json_str(&text).unwrap();
    assert_eq!(back.groups["1"].shortcut(), Some(key("Ctrl+Alt+1")));
    with.groups["1"].set_shortcut(None);
    assert_eq!(with.to_json_string().unwrap(), plain);
}

#[test]
fn the_owner_is_another_group() {
    let mut store = GroupStore::default();
    let mut a = Group::named("A");
    a.set_shortcut(Some(key("Ctrl+Alt+1")));
    let id = store.add(a);
    store.add(Group::named("B"));
    assert_eq!(store.shortcut_owner(key("Ctrl+Alt+1"), None), Some("A"));
    assert_eq!(store.shortcut_owner(key("Ctrl+Alt+1"), Some(&id)), None);
    assert_eq!(store.shortcut_owner(key("Ctrl+Alt+2"), None), None);
}
