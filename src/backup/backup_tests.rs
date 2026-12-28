use std::path::Path;

use serde_json::{json, Value};

use super::*;
use crate::import::test_util::*;
use crate::import::{apply, ImportOptions};
use crate::shell::com::ComGuard;
use crate::shell::lnk::read_lnk;

/// Source data dir with two groups (unknown fields everywhere) and real item files.
fn build_source(tag: &str) -> (TempDir, Value) {
    let dir = TempDir::new(tag);
    let paths = data_paths(dir.path());
    let apps = dir.path().join("apps");
    std::fs::create_dir_all(&apps).unwrap();
    let (a, b, c) = (touch(&apps, "a.exe"), touch(&apps, "b.exe"), touch(&apps, "c.exe"));
    let one = write_group_files(&paths, "Launcher's");
    let two = write_group_files(&paths, "Code & Creativity");
    let doc = json!({"1": group_json("Launcher's", &one, &[&a, &b], 2), "2": group_json("Code & Creativity", &two, &[&c], 1)});
    write_json(&paths.groups_file(), &doc);
    (dir, doc)
}

fn export_to(dir: &TempDir, source: &TempDir) -> std::path::PathBuf {
    let file = dir.path().join("backup.agz");
    export_backup(&data_paths(source.path()), &file).unwrap();
    file
}

fn group_icon_of(doc: &Value, key: &str) -> String {
    doc[key]["groupIcon"].as_str().unwrap().to_string()
}

#[test]
fn round_trip_keeps_every_field_and_order() {
    let _com = ComGuard::new();
    let (src, mut expected) = build_source("rt-src");
    let work = TempDir::new("rt-work");
    let file = export_to(&work, &src);
    let dest = TempDir::new("rt-dst");
    let ctx = context(dest.path());
    let plan = preview_agz(&file, &ctx.paths).unwrap();
    assert_eq!(plan.groups.len(), 2);
    assert!(plan.groups.iter().all(|g| !g.exists_already && g.missing_paths.is_empty()));
    let report = apply(&plan, &plan.all_names(), ImportOptions::default(), &ctx).unwrap();
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    let got = read_json(&ctx.paths.groups_file());
    for key in ["1", "2"] {
        let name = expected[key]["groupName"].as_str().unwrap().to_string();
        let icon = ctx.paths.groups_dir().join(&name).join(&name).join(format!("{name}_grid.ico"));
        expected[key]["groupIcon"] = json!(icon.to_string_lossy());
        assert!(Path::new(&group_icon_of(&got, key)).exists());
    }
    assert_eq!(got, expected);
    let keys: Vec<_> = got.as_object().unwrap().keys().collect();
    assert_eq!(keys, ["1", "2"]);
    let item_keys = |v: &Value| v["1"]["path"].as_object().unwrap().keys().cloned().collect::<Vec<_>>();
    assert_eq!(item_keys(&got), item_keys(&expected));
}

#[test]
fn group_shortcut_is_recreated_for_the_current_exe() {
    let _com = ComGuard::new();
    let (src, _) = build_source("lnk-src");
    let work = TempDir::new("lnk-work");
    let file = export_to(&work, &src);
    let dest = TempDir::new("lnk-dst");
    let ctx = context(dest.path());
    let plan = preview_agz(&file, &ctx.paths).unwrap();
    apply(&plan, &plan.all_names(), ImportOptions::default(), &ctx).unwrap();
    let lnk = ctx.paths.groups_dir().join("Launcher's").join("Launcher's.lnk");
    let info = read_lnk(&lnk).unwrap();
    assert_eq!(info.target.to_lowercase(), ctx.exe.to_string_lossy().to_lowercase());
    assert_eq!(info.args, "\"Launcher's\"");
    assert_eq!(info.description, "Launcher's - AppGroup Shortcut");
    assert!(info.icon_path.ends_with("Launcher's_grid.ico"));
}

#[test]
fn archive_has_forward_slash_entries_and_verbatim_json() {
    let (src, _) = build_source("zip-src");
    let work = TempDir::new("zip-work");
    let file = export_to(&work, &src);
    let mut zip = zip::ZipArchive::new(std::fs::File::open(&file).unwrap()).unwrap();
    let names: Vec<String> = zip.file_names().map(|n| n.unwrap().into_owned()).collect();
    assert!(names.iter().all(|n| !n.contains('\\')), "{names:?}");
    assert!(names.contains(&"appgroups.json".to_string()));
    assert!(names.contains(&"Groups/Launcher's/Launcher's/Launcher's_grid.ico".to_string()));
    let mut text = String::new();
    std::io::Read::read_to_string(&mut zip.by_name("appgroups.json").unwrap(), &mut text).unwrap();
    assert_eq!(text, std::fs::read_to_string(data_paths(src.path()).groups_file()).unwrap());
}

#[test]
fn same_name_overwrites_in_place_and_new_names_get_max_plus_one() {
    let _com = ComGuard::new();
    let (src, _) = build_source("ow-src");
    let work = TempDir::new("ow-work");
    let file = export_to(&work, &src);
    let dest = TempDir::new("ow-dst");
    let ctx = context(dest.path());
    let old = group_json("launcher's", Path::new("x.ico"), &[], 1);
    let other = group_json("Other", Path::new("y.ico"), &[], 1);
    write_json(&ctx.paths.groups_file(), &json!({"5": old, "9": other}));
    let plan = preview_agz(&file, &ctx.paths).unwrap();
    let exists: Vec<_> = plan.groups.iter().map(|g| (g.name.as_str(), g.exists_already)).collect();
    assert_eq!(exists, [("Launcher's", true), ("Code & Creativity", false)]);
    let report = apply(&plan, &plan.all_names(), ImportOptions::default(), &ctx).unwrap();
    assert_eq!(report.imported[0].key, "5");
    assert!(report.imported[0].overwritten);
    assert_eq!(report.imported[1].key, "10");
    let got = read_json(&ctx.paths.groups_file());
    assert_eq!(got["5"]["groupName"], "Launcher's");
    assert_eq!(got["9"]["groupName"], "Other");
}

#[test]
fn only_selected_groups_are_imported() {
    let _com = ComGuard::new();
    let (src, _) = build_source("sel-src");
    let work = TempDir::new("sel-work");
    let file = export_to(&work, &src);
    let dest = TempDir::new("sel-dst");
    let ctx = context(dest.path());
    let plan = preview_agz(&file, &ctx.paths).unwrap();
    apply(&plan, &["code & creativity".to_string()], ImportOptions::default(), &ctx).unwrap();
    let got = read_json(&ctx.paths.groups_file());
    assert_eq!(got.as_object().unwrap().len(), 1);
    assert!(!ctx.paths.groups_dir().join("Launcher's").exists());
}

#[test]
fn missing_paths_are_reported_and_dropped_only_on_request() {
    let _com = ComGuard::new();
    let src = TempDir::new("miss-src");
    let paths = data_paths(src.path());
    let ico = write_group_files(&paths, "G");
    let real = touch(src.path(), "real.exe");
    let gone = Path::new(r"Z:\gone\a.exe");
    let doc = json!({"1": group_json("G", &ico, &[&real, gone, Path::new(r"Z:\gone\b.exe")], 3)});
    write_json(&paths.groups_file(), &doc);
    let work = TempDir::new("miss-work");
    let file = export_to(&work, &src);
    let keep = TempDir::new("miss-keep");
    let ctx = context(keep.path());
    let plan = preview_agz(&file, &ctx.paths).unwrap();
    assert_eq!(plan.groups[0].missing_paths.len(), 2);
    apply(&plan, &plan.all_names(), ImportOptions::default(), &ctx).unwrap();
    assert_eq!(read_json(&ctx.paths.groups_file())["1"]["path"].as_object().unwrap().len(), 3);
    let drop = TempDir::new("miss-drop");
    let ctx = context(drop.path());
    let plan = preview_agz(&file, &ctx.paths).unwrap();
    let report = apply(&plan, &plan.all_names(), ImportOptions { drop_missing: true }, &ctx).unwrap();
    assert_eq!(report.imported[0].dropped_paths.len(), 2);
    let got = read_json(&ctx.paths.groups_file());
    assert_eq!(got["1"]["path"].as_object().unwrap().len(), 1);
    assert_eq!(got["1"]["groupCol"], 1);
}

#[test]
fn traversal_entries_and_bad_names_never_escape_the_data_dir() {
    let _com = ComGuard::new();
    let work = TempDir::new("evil-work");
    let file = work.path().join("evil.agz");
    let doc = json!({"1": group_json("Evil", Path::new("e.ico"), &[], 1), "2": group_json("..\\up", Path::new("e.ico"), &[], 1)});
    let mut zip = zip::ZipWriter::new(std::fs::File::create(&file).unwrap());
    let opts = zip::write::SimpleFileOptions::default();
    for (name, body) in [("appgroups.json", doc.to_string()), ("Groups/Evil/../../escape.txt", "x".into()), ("Groups/Evil/ok.txt", "y".into())] {
        zip.start_file(name, opts).unwrap();
        std::io::Write::write_all(&mut zip, body.as_bytes()).unwrap();
    }
    zip.finish().unwrap();
    let dest = TempDir::new("evil-dst");
    let ctx = context(dest.path());
    let plan = preview_agz(&file, &ctx.paths).unwrap();
    assert_eq!(plan.rejected, ["..\\up"]);
    apply(&plan, &plan.all_names(), ImportOptions::default(), &ctx).unwrap();
    assert!(ctx.paths.groups_dir().join("Evil").join("ok.txt").exists());
    assert!(!dest.path().join("escape.txt").exists());
    assert!(!dest.path().parent().unwrap().join("escape.txt").exists());
}

#[test]
fn a_shortcut_key_travels_and_is_dropped_on_a_clash() {
    let _com = ComGuard::new();
    let (src, mut doc) = build_source("key-src");
    doc["1"]["shortcut"] = json!("Ctrl+Alt+1");
    doc["2"]["shortcut"] = json!("Ctrl+Alt+2");
    write_json(&data_paths(src.path()).groups_file(), &doc);
    let work = TempDir::new("key-work");
    let file = export_to(&work, &src);
    let dest = TempDir::new("key-dst");
    let ctx = context(dest.path());
    let mut mine = group_json("Mine", Path::new("y.ico"), &[], 1);
    mine["shortcut"] = json!("Ctrl+Alt+2");
    write_json(&ctx.paths.groups_file(), &json!({"9": mine}));
    let plan = preview_agz(&file, &ctx.paths).unwrap();
    apply(&plan, &plan.all_names(), ImportOptions::default(), &ctx).unwrap();
    let got = read_json(&ctx.paths.groups_file());
    assert_eq!(got["9"]["shortcut"], "Ctrl+Alt+2");
    assert_eq!(got["10"]["shortcut"], "Ctrl+Alt+1", "a free key travels");
    assert!(got["11"].get("shortcut").is_none(), "the clashing one gets none: {}", got["11"]);
}
