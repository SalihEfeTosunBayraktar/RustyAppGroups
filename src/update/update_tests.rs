use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use super::http::tag_of;
use super::*;
use crate::config::embedded_app;
use crate::import::test_util::{data_paths, TempDir};
use crate::model::Settings;

const HOUR: u64 = 3600;

fn cfg() -> UpdateConfig {
    embedded_app().updates.clone()
}

/// Runs one check at `now` with a fake release; returns how often the network was asked.
fn check(enabled: bool, paths: &DataPaths, now: u64, tag: Option<&'static str>) -> usize {
    let calls = Arc::new(AtomicUsize::new(0));
    let seen = calls.clone();
    let fetch = move |_: &UpdateConfig| {
        seen.fetch_add(1, Ordering::SeqCst);
        tag.map(str::to_string)
    };
    if let Some(work) = begin(enabled, paths.clone(), cfg(), now, fetch) {
        work();
    }
    calls.load(Ordering::SeqCst)
}

#[test]
fn off_means_no_network_call_at_all() {
    assert!(!due(false, None, 1_000_000, 24));
    assert!(!due(false, Some(0), 1_000_000, 24));
    let dir = TempDir::new("update-off");
    let paths = data_paths(dir.path());
    assert_eq!(check(false, &paths, 1_000_000, Some("v9.0.0")), 0);
    assert!(load(&paths, &cfg()).is_none(), "not even a file");
}

#[test]
fn once_a_day_and_failures_stay_silent() {
    let dir = TempDir::new("update-daily");
    let paths = data_paths(dir.path());
    paths.ensure_dirs().unwrap();
    let start = 1_000_000;
    assert_eq!(check(true, &paths, start, Some("v0.2.0")), 1);
    assert_eq!(check(true, &paths, start + 23 * HOUR, Some("v0.3.0")), 0);
    assert_eq!(check(true, &paths, start + 24 * HOUR, None), 1);
    assert_eq!(load(&paths, &cfg()).unwrap().latest, "0.2.0", "a failure keeps what was known");
    assert_eq!(check(true, &paths, start + 25 * HOUR, None), 0, "the failed attempt counts");
    assert!(due(true, Some(start + 100 * HOUR), start, 24), "clock set back");
}

#[test]
fn versions_compare_as_numbers() {
    let v = |t: &str| parse(t).unwrap();
    assert!(newer(v("v0.1.10"), v("0.1.9")) && newer(v("1.0"), v("0.9.9")));
    assert!(!newer(v("v0.1.4"), v("0.1.4")) && !newer(v("0.1.3"), v("0.1.4")));
    for bad in ["", "v", "1..2", "1.2.3.4", "1.2.3-beta", "latest", "1.+2"] {
        assert_eq!(parse(bad), None, "{bad:?}");
    }
}

#[test]
fn only_a_newer_release_is_told_and_only_when_on() {
    let dir = TempDir::new("update-available");
    let paths = data_paths(dir.path());
    paths.ensure_dirs().unwrap();
    assert_eq!(available(true, &paths, &cfg(), "0.1.4"), None);
    check(true, &paths, 1_000_000, Some("v0.1.5"));
    assert_eq!(available(true, &paths, &cfg(), "0.1.4"), Some("0.1.5".into()));
    assert_eq!(available(true, &paths, &cfg(), "0.1.5"), None);
    assert_eq!(available(false, &paths, &cfg(), "0.1.4"), None);
}

#[test]
fn the_old_appgroup_key_does_not_switch_it_on() {
    let old = Settings::from_json_str(r#"{"CheckForUpdatesOnStartup": true}"#).unwrap();
    assert!(old.check_for_updates_on_startup && !old.notify_new_version);
    assert!(!Settings::default().notify_new_version);
}

#[test]
fn the_tag_is_read_from_a_release_answer() {
    assert_eq!(tag_of(br#"{"tag_name":"v0.1.5","name":"x"}"#), Some("v0.1.5".into()));
    assert_eq!(tag_of(br#"{"message":"Not Found"}"#), None);
    assert_eq!(tag_of(b"<html>"), None);
}

/// Asks the real GitHub once: `cargo test real_latest_release -- --ignored --nocapture`.
#[test]
#[ignore = "network"]
fn real_latest_release() {
    let tag = fetch_latest(&cfg(), &embedded_app().app.app_name);
    println!("latest release: {tag:?}");
    assert!(tag.as_deref().and_then(parse).is_some());
}
