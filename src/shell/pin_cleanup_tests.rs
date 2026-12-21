use std::path::{Path, PathBuf};

use super::com::ComGuard;
use super::lnk::read_lnk;
use super::lnk_write::{group_lnk_spec, write_lnk};
use super::pin_cleanup::*;

const OURS: &str = r"C:\x\RustyAppGroups.exe";

fn suffixes() -> Vec<String> {
    vec!["_bw.ico".to_string(), "_alt.ico".to_string()]
}

fn setup(tag: &str) -> (PathBuf, PathBuf, PathBuf) {
    let root = std::env::temp_dir().join(format!("appgroup-rs-cleanup-{tag}-{}", std::process::id()));
    let (pins, groups) = (root.join("pins"), root.join("Groups").join("Dev"));
    std::fs::create_dir_all(&pins).unwrap();
    std::fs::create_dir_all(&groups).unwrap();
    (root, pins, groups)
}

fn run(pins: &Path, root: &Path, groups: &[PinGroup], events: &mut Vec<String>) -> usize {
    let ev = std::cell::RefCell::new(events);
    let n = cleanup_with(pins, "rustyappgroups.exe", groups, &root.join("Groups"), &suffixes(), &mut || ev.borrow_mut().push("flush".into()), &mut |p| {
        ev.borrow_mut().push(p.file_name().unwrap().to_string_lossy().into_owned())
    });
    n
}

fn icon_of(lnk: &Path) -> String {
    read_lnk(lnk).unwrap().icon_path.to_lowercase()
}

#[test]
fn leftovers_are_repointed_deleted_and_flushed_once_then_later_runs_do_nothing() {
    let _com = ComGuard::new();
    let (root, pins, dir) = setup("once");
    let icon = dir.join("Dev_grid.ico");
    let (bw, alt, keep) = (dir.join("Dev_grid_bw.ico"), dir.join("Dev_grid_alt.ico"), dir.join("Dev_grid.png"));
    [&icon, &bw, &alt, &keep].iter().for_each(|f| std::fs::write(f, b"x").unwrap());
    let groups = vec![PinGroup { name: "Dev".into(), icon: icon.clone() }, PinGroup { name: "Web".into(), icon: dir.join("Web_grid.ico") }];
    write_lnk(&pins.join("Dev.lnk"), &group_lnk_spec("Dev", Path::new(OURS), &bw)).unwrap();
    write_lnk(&pins.join("Web.lnk"), &group_lnk_spec("Web", Path::new(OURS), &dir.join("Web_grid.ico"))).unwrap();
    // AppGroup's own pin of the same group name keeps its icon, and so does the file it uses
    let theirs = dir.join("Other_grid_alt.ico");
    std::fs::write(&theirs, b"x").unwrap();
    write_lnk(&pins.join("Dev (AppGroup).lnk"), &group_lnk_spec("Dev", Path::new(r"C:\y\AppGroup.exe"), &theirs)).unwrap();

    let mut events = Vec::new();
    assert_eq!(run(&pins, &root, &groups, &mut events), 3);
    assert_eq!(icon_of(&pins.join("Dev.lnk")), icon.to_string_lossy().to_lowercase());
    assert_eq!(icon_of(&pins.join("Dev (AppGroup).lnk")), theirs.to_string_lossy().to_lowercase());
    assert!(!bw.exists() && !alt.exists() && keep.exists() && theirs.exists());
    assert_eq!(events[0], "flush");
    events[1..].sort();
    assert_eq!(&events[1..], ["Dev.lnk", "Web.lnk"], "one notification per pin of ours, none for the foreign one");

    let mut again = Vec::new();
    assert_eq!(run(&pins, &root, &groups, &mut again), 0);
    assert!(again.is_empty(), "later starts send nothing: {again:?}");
    std::fs::remove_dir_all(&root).ok();
}

#[test]
fn files_outside_the_groups_folder_and_files_a_pin_still_uses_stay() {
    let _com = ComGuard::new();
    let (root, pins, dir) = setup("keep");
    let outside = root.join("Elsewhere");
    std::fs::create_dir_all(&outside).unwrap();
    let (stray, used, missing_icon) = (outside.join("Dev_grid_bw.ico"), dir.join("Dev_grid_bw.ico"), dir.join("Dev_grid.ico"));
    std::fs::write(&stray, b"x").unwrap();
    std::fs::write(&used, b"x").unwrap();
    write_lnk(&pins.join("Dev.lnk"), &group_lnk_spec("Dev", Path::new(OURS), &used)).unwrap();
    let groups = vec![PinGroup { name: "Dev".into(), icon: missing_icon.clone() }, PinGroup { name: "Gone".into(), icon: outside.join("Gone_grid.ico") }];
    let mut events = Vec::new();
    // The colour icon is missing, so the pin cannot be repointed and its file must stay; the stray copy is not ours to delete
    assert_eq!(run(&pins, &root, &groups, &mut events), 0);
    assert!(events.is_empty() && stray.exists() && used.exists());
    assert_eq!(icon_of(&pins.join("Dev.lnk")), used.to_string_lossy().to_lowercase());
    std::fs::remove_dir_all(&root).ok();
}
