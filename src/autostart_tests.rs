use super::*;
use crate::config::embedded_app;

#[test]
fn command_line_quotes_exe_and_appends_flag() {
    assert_eq!(command_line(Path::new(r"C:\A B\app.exe"), "--silent"), r#""C:\A B\app.exe" --silent"#);
}

#[test]
fn decide_covers_all_cases() {
    assert_eq!(decide(None, "x", true), Action::Write);
    assert_eq!(decide(Some("old"), "x", true), Action::Write);
    assert_eq!(decide(Some("X"), "x", true), Action::Nothing);
    assert_eq!(decide(Some("x"), "x", false), Action::Remove);
    assert_eq!(decide(None, "x", false), Action::Nothing);
}

#[test]
fn registry_round_trip_uses_a_test_value_and_cleans_up() {
    let meta = &embedded_app().app;
    let name = format!("appgroup-rs-test-{}", std::process::id());
    let exe = Path::new(r"C:\Test\app.exe");
    assert_eq!(reconcile_named(meta, &name, exe, true).unwrap(), Action::Write);
    assert_eq!(read_value(&meta.registry_run_key, &name).unwrap(), r#""C:\Test\app.exe" --silent"#);
    assert_eq!(reconcile_named(meta, &name, exe, true).unwrap(), Action::Nothing);
    assert_eq!(reconcile_named(meta, &name, exe, false).unwrap(), Action::Remove);
    assert!(read_value(&meta.registry_run_key, &name).is_none());
}

#[test]
fn remove_legacy_deletes_old_entries_and_preserves_current() {
    let key = &embedded_app().app.registry_run_key;
    let old = format!("appgroup-rs-legacy-test-{}", std::process::id());
    let cur = format!("RustyAppGroups-cur-test-{}", std::process::id());
    write_value(key, &old, r#""C:\Old\app.exe" --silent"#).unwrap();
    write_value(key, &cur, r#""C:\New\app.exe" --silent"#).unwrap();
    remove_legacy(key, &cur, &[old.clone(), cur.clone()]);
    assert!(read_value(key, &old).is_none());
    assert!(read_value(key, &cur).is_some());
    delete_value(key, &cur);
}
