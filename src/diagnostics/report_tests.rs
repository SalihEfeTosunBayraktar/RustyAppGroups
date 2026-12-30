use super::report::{build_report, create_report, private_names, ReportInput};
use super::scrub::Private;
use super::system::local_time;
use crate::import::test_util::{data_paths, TempDir};
use crate::model::{Group, GroupStore, PathData, Settings};
use crate::AppError;

fn store() -> GroupStore {
    let mut group = Group::named("Gizli Oyunlar");
    group.path.insert(r"C:\Nowhere\Mystery Game.exe".into(), PathData { tooltip: Some("Takma Ad".into()), ..PathData::default() });
    group.path.insert(r"C:\Windows\explorer.exe".into(), PathData::default());
    group.path.insert("steam://rungameid/77".into(), PathData::default());
    group.add_section("Favoriler");
    let mut store = GroupStore::default();
    store.groups.insert("1".into(), group);
    store
}

fn text(store: Result<GroupStore, AppError>, events: &[&str]) -> String {
    let private = Private { names: store.as_ref().map(private_names).unwrap_or_default(), own_files: vec!["appgroups.json".into()] };
    let input = ReportInput { app_name: "RustyAppGroups", now: local_time(), settings: &Settings::default(), store: &store, events: events.iter().map(|e| e.to_string()).collect() };
    build_report(&input, &private)
}

#[test]
fn the_report_tells_the_problem_and_nothing_personal() {
    let text = text(Ok(store()), &["10:00:00.000 start (exe): Windows error 2", r"10:00:01.000 write C:\Users\Zeynep\Groups\Gizli Oyunlar\a.ico: denied", "10:00:02.000 mystery game, Takma Ad, Favoriler"]);
    for wanted in [env!("CARGO_PKG_VERSION"), "build ", "scale ", "group 1: 3 items (exe 2, other 1), missing 1,", "sections 1", "Windows error 2", "write <path>: denied"] {
        assert!(text.contains(wanted), "missing {wanted}:\n{text}");
    }
    for hidden in ["Gizli", "Mystery", "mystery", "Nowhere", "Takma", "Favoriler", "Zeynep", "steam", "77\r"] {
        assert!(!text.contains(hidden), "leaked {hidden}:\n{text}");
    }
    assert_eq!(text.matches("\r\n").count(), text.matches('\n').count());
}

#[test]
fn an_unreadable_groups_file_is_reported() {
    let error = AppError::Storage(r"read C:\Users\Zeynep\appgroups.json: denied".into());
    assert!(text(Err(error), &[]).contains("storage error: read <path appgroups.json>: denied"));
}

#[test]
fn the_file_is_named_by_time_and_written_to_the_given_folder() {
    let dir = TempDir::new("bug-report");
    let paths = data_paths(dir.path());
    store().save(&paths.groups_file(), ".tmp").unwrap();
    let path = create_report(dir.path(), "RustyAppGroups", &paths, &Settings::default()).unwrap();
    let name = path.file_name().unwrap().to_string_lossy().into_owned();
    assert!(name.starts_with("RustyAppGroups-20") && name.ends_with(".txt") && name.len() == "RustyAppGroups-2026-12-31_010512.txt".len(), "{name}");
    let text = std::fs::read_to_string(&path).unwrap();
    let user = std::env::var("USERNAME").unwrap_or_default();
    assert!(text.contains("group 1: 3 items") && !text.contains("build ?") && (user.len() < 3 || !text.contains(&user)));
    assert!(create_report(&dir.path().join("missing"), "x", &paths, &Settings::default()).is_err());
}

#[test]
#[ignore = "reads this PC's own groups (never writes them); set REPORT_DIR"]
fn write_a_real_report() {
    let paths = crate::paths::DataPaths::from_local_appdata(crate::config::embedded_app().paths.clone()).unwrap();
    let settings = Settings::load(&paths.settings_file()).unwrap();
    let path = create_report(std::path::Path::new(&std::env::var("REPORT_DIR").unwrap()), "RustyAppGroups", &paths, &settings).unwrap();
    let report = std::fs::read_to_string(path).unwrap().to_lowercase();
    // A name that is also a word of an empty report ("Windows") tells nothing
    let words = text(Ok(GroupStore::default()), &[]).to_lowercase() + "group layout";
    let names = private_names(&GroupStore::load(&paths.groups_file()).unwrap());
    let leaked: Vec<String> = names.into_iter().filter(|n| n.len() > 3 && report.contains(&n.to_lowercase()) && !words.contains(&n.to_lowercase())).collect();
    assert!(leaked.is_empty(), "{leaked:?}");
}
