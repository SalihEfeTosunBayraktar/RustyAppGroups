use super::*;

const SAMPLE: &str = r#"{
  "1": {"groupName":"Alpha","groupCol":2,"groupIcon":"a.ico","path":{"z.exe":{"tooltip":null,"args":"-x","icon":"z.png"},"a.exe":{"tooltip":"A","args":"","icon":"a.png","futureItem":7}},"futureGroup":{"k":1}},
  "5": {"groupName":"beta","path":{}}
}"#;

fn store() -> GroupStore {
    GroupStore::from_json_str(SAMPLE).unwrap()
}

#[test]
fn defaults_apply_when_fields_are_missing() {
    let s = store();
    let g = &s.groups["5"];
    assert_eq!(g.columns(), 3);
    assert_eq!(g.label_size(), 12);
    assert_eq!(g.label_position(), "Bottom");
    assert_eq!(g.header_position(), "Top");
    assert_eq!(g.layout(), "Default");
    assert_eq!(g.sort_mode(), "Manual");
    assert!(!g.labels_shown() && !g.on_tray() && !g.group_header);
}

#[test]
fn path_order_is_preserved() {
    let s = store();
    let keys: Vec<_> = s.groups["1"].path.keys().map(String::as_str).collect();
    assert_eq!(keys, ["z.exe", "a.exe"]);
    let out = s.to_json_string().unwrap();
    assert!(out.find("z.exe").unwrap() < out.find("a.exe").unwrap());
}

#[test]
fn unknown_fields_survive_round_trip() {
    let s = store();
    assert_eq!(s.groups["1"].extra["futureGroup"]["k"], 1);
    assert_eq!(s.groups["1"].path["a.exe"].extra["futureItem"], 7);
    let again = GroupStore::from_json_str(&s.to_json_string().unwrap()).unwrap();
    assert_eq!(again, s);
    let v: serde_json::Value = serde_json::from_str(&s.to_json_string().unwrap()).unwrap();
    assert_eq!(v["1"]["futureGroup"]["k"], 1);
    assert!(v["5"].get("sortMode").is_none());
}

#[test]
fn next_id_is_max_plus_one() {
    let mut s = store();
    assert_eq!(s.next_id(), "6");
    assert_eq!(GroupStore::default().next_id(), "1");
    assert_eq!(s.add(Group::named("gamma")), "6");
}

#[test]
fn renumber_rekeys_in_order() {
    let mut s = store();
    s.add(Group::named("gamma"));
    s.renumber();
    let ids: Vec<_> = s.groups.keys().map(String::as_str).collect();
    assert_eq!(ids, ["1", "2", "3"]);
    assert_eq!(s.groups["2"].group_name, "beta");
}

#[test]
fn name_lookup_and_uniqueness_ignore_case() {
    let s = store();
    assert_eq!(s.find_by_name("ALPHA").unwrap().0, "1");
    assert!(s.find_by_name("nope").is_none());
    assert!(!s.is_name_unique("Beta", None));
    assert!(s.is_name_unique("Beta", Some("5")));
    assert!(s.is_name_unique("delta", None));
}

#[test]
fn save_and_load_use_atomic_write() {
    let dir = std::env::temp_dir().join(format!("appgroup-rs-store-{}", std::process::id()));
    let file = dir.join("appgroups.json");
    assert!(GroupStore::load(&file).unwrap().groups.is_empty());
    store().save(&file, ".tmp").unwrap();
    assert!(!dir.join("appgroups.json.tmp").exists());
    assert_eq!(GroupStore::load(&file).unwrap(), store());
    std::fs::remove_dir_all(&dir).unwrap();
}
