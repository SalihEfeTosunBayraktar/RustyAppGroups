use super::{AppIdentity, GroupStore, IDENTITY_KEY};

const OLD_FILE: &str = r#"{"1":{"groupName":"A","groupHeader":false,"groupIcon":"","path":{"C:\\x\\a.exe":{"tooltip":null,"args":null,"icon":null,"future":7}}}}"#;

#[test]
fn files_without_identity_load_and_round_trip_unchanged() {
    let store = GroupStore::from_json_str(OLD_FILE).unwrap();
    let data = &store.groups["1"].path["C:\\x\\a.exe"];
    assert_eq!(data.identity(), None);
    let again: serde_json::Value = serde_json::from_str(&store.to_json_string().unwrap()).unwrap();
    assert_eq!(again, serde_json::from_str::<serde_json::Value>(OLD_FILE).unwrap());
}

#[test]
fn identity_round_trips_next_to_unknown_fields() {
    let mut store = GroupStore::from_json_str(OLD_FILE).unwrap();
    let id = AppIdentity { aumid: Some("com.squirrel.Discord.Discord".into()), lnk: None };
    store.groups["1"].path["C:\\x\\a.exe"].set_identity(&id);
    let text = store.to_json_string().unwrap();
    assert!(text.contains(IDENTITY_KEY) && !text.contains("\"lnk\""));
    let back = GroupStore::from_json_str(&text).unwrap();
    let data = &back.groups["1"].path["C:\\x\\a.exe"];
    assert_eq!(data.identity(), Some(id));
    assert_eq!(data.extra["future"], 7);
}

#[test]
fn empty_or_malformed_identity_is_none_and_empty_set_removes_the_key() {
    let mut store = GroupStore::from_json_str(OLD_FILE).unwrap();
    let data = &mut store.groups["1"].path["C:\\x\\a.exe"];
    data.extra.insert(IDENTITY_KEY.into(), serde_json::json!("garbage"));
    assert_eq!(data.identity(), None);
    data.set_identity(&AppIdentity::default());
    assert!(!data.extra.contains_key(IDENTITY_KEY));
}
