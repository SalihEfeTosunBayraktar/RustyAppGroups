use super::*;
use crate::model::GroupStore;

fn check(label: &str, content: &[u8]) -> (bool, Option<Vec<u8>>, bool) {
    let dir = std::env::temp_dir().join(format!("appgroup-rs-recover-{label}-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let file = dir.join("appgroups.json");
    fs::write(&file, content).unwrap();
    let moved = set_aside_if_damaged(&file, |t| GroupStore::from_json_str(t).is_ok());
    let result = (moved, fs::read(dir.join("appgroups.json.bad")).ok(), file.exists());
    let _ = fs::remove_dir_all(dir);
    result
}

#[test]
fn damaged_text_and_bytes_are_kept_as_bad() {
    assert_eq!(check("json", b"{ not json"), (true, Some(b"{ not json".to_vec()), false));
    assert_eq!(check("bytes", &[0xFF, 0xFE, 0x9C]), (true, Some(vec![0xFF, 0xFE, 0x9C]), false));
}

#[test]
fn readable_files_and_a_byte_order_mark_stay_in_place() {
    assert_eq!(check("good", b"{}"), (false, None, true));
    assert_eq!(check("bom", b"\xEF\xBB\xBF{}"), (false, None, true));
}

#[test]
fn a_missing_file_is_not_damage() {
    let missing = std::env::temp_dir().join("appgroup-rs-recover-missing").join("settings.json");
    assert!(!set_aside_if_damaged(&missing, |_| false));
}
