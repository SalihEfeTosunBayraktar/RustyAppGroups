use appgroup_rs::model::GroupStore;
use serde_json::Value;

const FIXTURE: &str = include_str!("fixtures/appgroups.json");

fn fixture_text() -> &'static str {
    FIXTURE.trim_start_matches('\u{feff}')
}

#[test]
fn real_appgroups_json_round_trips_as_equal_value() {
    let store = GroupStore::from_json_str(fixture_text()).unwrap();
    assert!(store.groups.len() >= 5);
    let original: Value = serde_json::from_str(fixture_text()).unwrap();
    let written: Value = serde_json::from_str(&store.to_json_string().unwrap()).unwrap();
    assert_eq!(original, written);
}

#[test]
fn round_trip_preserves_key_order() {
    let store = GroupStore::from_json_str(fixture_text()).unwrap();
    let original: Value = serde_json::from_str(fixture_text()).unwrap();
    let written: Value = serde_json::from_str(&store.to_json_string().unwrap()).unwrap();
    let keys = |v: &Value| v.as_object().unwrap().keys().cloned().collect::<Vec<_>>();
    assert_eq!(keys(&original), keys(&written));
    for (id, group) in original.as_object().unwrap() {
        assert_eq!(keys(group), keys(&written[id]), "group {id}");
        assert_eq!(keys(&group["path"]), keys(&written[id]["path"]), "paths of {id}");
    }
}
