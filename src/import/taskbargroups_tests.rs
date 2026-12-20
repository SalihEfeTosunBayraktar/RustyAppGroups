use std::path::Path;

use super::taskbargroups::*;
use super::test_util::*;
use super::{apply, ImportOptions};
use crate::shell::com::ComGuard;
use crate::shell::lnk::read_lnk;

fn write_group(config: &Path, folder: &str, xml: &str, with_icons: bool) {
    let dir = config.join(folder);
    std::fs::create_dir_all(dir.join("Icons")).unwrap();
    std::fs::write(dir.join("ObjectData.xml"), xml).unwrap();
    if with_icons {
        std::fs::write(dir.join("GroupIcon.ico"), b"ico").unwrap();
        std::fs::write(dir.join("GroupImage.png"), b"png").unwrap();
        std::fs::write(dir.join("Icons").join("Notepad.png"), b"item-png").unwrap();
    }
}

const GAMES: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<Category>
  <Name>Games</Name><Width>5</Width>
  <ShortcutList>
    <ProgramShortcut><Name>Notepad</Name><FilePath>C:\Windows\notepad.exe</FilePath><Arguments> -x </Arguments></ProgramShortcut>
    <ProgramShortcut><Name>Gone</Name><FilePath>Z:\gone\g.exe</FilePath></ProgramShortcut>
    <ProgramShortcut><Name>Empty</Name><FilePath> </FilePath></ProgramShortcut>
  </ShortcutList>
</Category>"#;

#[test]
fn preview_reads_name_width_items_and_missing_paths() {
    let tmp = TempDir::new("tbg-prev");
    let config = tmp.path().join("config");
    write_group(&config, "games-folder", GAMES, true);
    write_group(&config, "Bare", "<Category><Width>x</Width></Category>", false);
    std::fs::create_dir_all(config.join("no-xml")).unwrap();
    let dest = TempDir::new("tbg-prev-dst");
    let plan = preview_taskbargroups(&config, &data_paths(dest.path())).unwrap();
    let names: Vec<_> = plan.groups.iter().map(|g| g.name.as_str()).collect();
    assert_eq!(names, ["Bare", "Games"]);
    let games = &plan.groups[1];
    assert_eq!(games.item_count, 2);
    assert_eq!(games.missing_paths, [r"Z:\gone\g.exe"]);
    assert_eq!(games.group.group_col, Some(5));
    assert!(games.icon_preview.is_some());
    assert_eq!(plan.groups[0].group.group_col, Some(3));
}

#[test]
fn apply_copies_icons_clamps_columns_and_writes_the_shortcut() {
    let _com = ComGuard::new();
    let tmp = TempDir::new("tbg-apply");
    let config = tmp.path().join("config");
    write_group(&config, "games-folder", GAMES, true);
    let dest = TempDir::new("tbg-apply-dst");
    let ctx = context(dest.path());
    let plan = preview_taskbargroups(&config, &ctx.paths).unwrap();
    let report = apply(&plan, &plan.all_names(), ImportOptions { drop_missing: true }, &ctx).unwrap();
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    let json = read_json(&ctx.paths.groups_file());
    let group = &json["1"];
    assert_eq!(group["groupCol"], 1);
    assert_eq!(group["path"].as_object().unwrap().len(), 1);
    let item = &group["path"][r"C:\Windows\notepad.exe"];
    assert_eq!(item["tooltip"], "Notepad");
    assert_eq!(item["args"], "-x");
    assert_eq!(std::fs::read(item["icon"].as_str().unwrap()).unwrap(), b"item-png");
    assert!(group["groupIcon"].as_str().unwrap().ends_with("Games_regular.ico"));
    assert!(ctx.paths.groups_dir().join("Games").join("Games").join("Games_regular.png").exists());
    let info = read_lnk(&ctx.paths.groups_dir().join("Games").join("Games.lnk")).unwrap();
    assert_eq!(info.args, "\"Games\"");
}

#[test]
fn config_folder_is_found_directly_or_one_level_down() {
    let tmp = TempDir::new("tbg-cfg");
    let nested = tmp.path().join("TaskbarGroups-1.2").join("config");
    std::fs::create_dir_all(&nested).unwrap();
    assert_eq!(resolve_config_dir(tmp.path()).unwrap(), nested);
    std::fs::create_dir_all(tmp.path().join("config")).unwrap();
    assert_eq!(resolve_config_dir(tmp.path()).unwrap(), tmp.path().join("config"));
    let empty = TempDir::new("tbg-cfg-empty");
    assert!(resolve_config_dir(empty.path()).is_err());
}
