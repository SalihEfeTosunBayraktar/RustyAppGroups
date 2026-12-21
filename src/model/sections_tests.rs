use super::{GroupStore, Section, SectionStyle, ITEM_SECTION_KEY, SECTIONS_KEY, SECTION_STYLE_KEY};

const OLD_FILE: &str = r#"{"1":{"groupName":"A","groupHeader":false,"groupIcon":"","path":{"C:\\x\\a.exe":{"tooltip":null,"args":null,"icon":null},"C:\\x\\b.exe":{"tooltip":null,"args":null,"icon":null,"future":7}},"futureGroup":1}}"#;

fn store() -> GroupStore {
    GroupStore::from_json_str(OLD_FILE).unwrap()
}

#[test]
fn files_without_sections_load_and_round_trip_unchanged() {
    let s = store();
    let g = &s.groups["1"];
    assert!(g.sections().is_empty());
    assert_eq!(g.section_style(), SectionStyle::Shelves);
    assert_eq!(g.section_band(&[], "C:\\x\\a.exe"), 0);
    let again: serde_json::Value = serde_json::from_str(&s.to_json_string().unwrap()).unwrap();
    assert_eq!(again, serde_json::from_str::<serde_json::Value>(OLD_FILE).unwrap());
}

#[test]
fn sections_and_assignments_round_trip_next_to_unknown_fields() {
    let mut s = store();
    let g = s.groups.get_mut("1").unwrap();
    let work = g.add_section("Work");
    let media = g.add_section("Media");
    assert_eq!((work, media), (1, 2));
    g.set_section_style(SectionStyle::Columns);
    g.path["C:\\x\\b.exe"].set_section(Some(media));
    let text = s.to_json_string().unwrap();
    assert!(text.contains(SECTIONS_KEY) && text.contains(SECTION_STYLE_KEY) && text.contains(ITEM_SECTION_KEY));
    let back = GroupStore::from_json_str(&text).unwrap();
    let g = &back.groups["1"];
    let list = g.sections();
    assert_eq!(list, vec![Section { id: 1, name: "Work".into(), color: None }, Section { id: 2, name: "Media".into(), color: None }]);
    assert_eq!(g.section_style(), SectionStyle::Columns);
    assert_eq!(g.section_band(&list, "C:\\x\\a.exe"), 0);
    assert_eq!(g.section_band(&list, "C:\\x\\b.exe"), 2);
    assert_eq!(g.path["C:\\x\\b.exe"].extra["future"], 7);
    assert_eq!(g.extra["futureGroup"], 1);
}

#[test]
fn removing_sections_clears_items_and_keys() {
    let mut s = store();
    let g = s.groups.get_mut("1").unwrap();
    let id = g.add_section("Work");
    g.set_section_style(SectionStyle::Columns);
    g.path["C:\\x\\a.exe"].set_section(Some(id));
    g.remove_section(id);
    assert!(g.path["C:\\x\\a.exe"].section().is_none());
    assert!(!g.extra.contains_key(SECTIONS_KEY) && !g.extra.contains_key(SECTION_STYLE_KEY));
    let again: serde_json::Value = serde_json::from_str(&s.to_json_string().unwrap()).unwrap();
    assert_eq!(again, serde_json::from_str::<serde_json::Value>(OLD_FILE).unwrap());
}

#[test]
fn malformed_values_and_unknown_ids_fall_back_to_the_unnamed_section() {
    let mut s = store();
    let g = s.groups.get_mut("1").unwrap();
    g.extra.insert(SECTIONS_KEY.into(), serde_json::json!("garbage"));
    g.path["C:\\x\\a.exe"].extra.insert(ITEM_SECTION_KEY.into(), serde_json::json!(9));
    assert!(g.sections().is_empty());
    let list = [Section { id: 1, name: String::new(), color: None }];
    assert_eq!(g.section_band(&list, "C:\\x\\a.exe"), 0);
    assert_eq!(g.add_section("X"), 1);
}

#[test]
fn section_color_validates_normalizes_and_omits_when_none() {
    let mut s = store();
    let id = s.groups.get_mut("1").unwrap().add_section("Work");
    assert!(!s.to_json_string().unwrap().contains("\"color\""));
    assert!(s.groups.get_mut("1").unwrap().set_section_color(id, Some("5b8def")));
    assert_eq!(s.groups["1"].sections()[0].color.as_deref(), Some("#5B8DEF"));
    assert!(s.to_json_string().unwrap().contains("\"#5B8DEF\""));
    assert!(s.groups.get_mut("1").unwrap().set_section_color(id, Some("not-a-color")));
    assert_eq!(s.groups["1"].sections()[0].color, None);
    assert!(!s.to_json_string().unwrap().contains("\"color\""));
}

#[test]
fn moving_item_between_bands_updates_section_and_order() {
    let mut s = store();
    let g = s.groups.get_mut("1").unwrap();
    g.path.insert("C:\\x\\c.exe".into(), super::PathData::default());
    let work = g.add_section("Work");
    let media = g.add_section("Media");
    let list = g.sections();
    assert!(g.move_item_to_band(&list, 0, 1, 0, true));
    assert_eq!(g.path["C:\\x\\a.exe"].section(), Some(work));
    assert!(g.move_item_to_band(&list, 1, 2, 0, true));
    assert_eq!(g.path["C:\\x\\c.exe"].section(), Some(media));
    let keys: Vec<&str> = g.path.keys().map(String::as_str).collect();
    assert_eq!(keys, ["C:\\x\\b.exe", "C:\\x\\a.exe", "C:\\x\\c.exe"]);
    assert!(g.move_item_to_band(&list, 1, 0, 0, true));
    assert_eq!(g.path["C:\\x\\a.exe"].section(), None);
    let keys: Vec<&str> = g.path.keys().map(String::as_str).collect();
    assert_eq!(keys, ["C:\\x\\a.exe", "C:\\x\\b.exe", "C:\\x\\c.exe"]);
}
