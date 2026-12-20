use super::*;
use crate::shell::lnk::read_lnk;

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("agrs-lnkw-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn write_then_read_back_every_field() {
    let _com = ComGuard::new();
    let dir = temp_dir("fields");
    let spec = LnkSpec {
        target: r"C:\Windows\notepad.exe".into(),
        args: "--flag \"x y\"".into(),
        description: "Dev - AppGroup Shortcut".into(),
        icon_path: r"C:\Windows\System32\shell32.dll".into(),
        icon_index: 3,
        working_dir: r"C:\Windows".into(),
        ..LnkSpec::default()
    };
    let lnk = dir.join("t.lnk");
    write_lnk(&lnk, &spec).unwrap();
    let info = read_lnk(&lnk).unwrap();
    assert!(info.target.to_lowercase().ends_with("notepad.exe"), "{}", info.target);
    assert_eq!(info.args, spec.args);
    assert_eq!(info.description, spec.description);
    assert_eq!(info.icon_index, 3);
    assert!(info.icon_path.to_lowercase().ends_with("shell32.dll"));
    assert_eq!(info.working_dir, spec.working_dir);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn group_shortcut_matches_appgroup_layout() {
    let _com = ComGuard::new();
    let dir = temp_dir("group");
    let exe = Path::new(r"C:\Windows\notepad.exe");
    let ico = dir.join("Dev_regular.ico");
    let lnk = write_group_shortcut(&dir.join("Groups"), "Dev", exe, &ico).unwrap();
    assert_eq!(lnk, dir.join("Groups").join("Dev").join("Dev.lnk"));
    let info = read_lnk(&lnk).unwrap();
    assert_eq!(info.args, "\"Dev\"");
    assert_eq!(info.description, "Dev - AppGroup Shortcut");
    assert_eq!(info.working_dir, r"C:\Windows");
    assert_eq!(PathBuf::from(&info.icon_path), ico);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn rewriting_replaces_the_previous_target() {
    let _com = ComGuard::new();
    let dir = temp_dir("rewrite");
    let lnk = dir.join("r.lnk");
    let mut spec = group_lnk_spec("A", Path::new(r"C:\Windows\notepad.exe"), Path::new("a.ico"));
    write_lnk(&lnk, &spec).unwrap();
    spec.target = r"C:\Windows\explorer.exe".into();
    write_lnk(&lnk, &spec).unwrap();
    assert!(read_lnk(&lnk).unwrap().target.to_lowercase().ends_with("explorer.exe"));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn app_id_is_stable_case_insensitive_and_distinct() {
    assert_eq!(group_app_id("Dev"), group_app_id("dev"));
    assert_ne!(group_app_id("Dev"), group_app_id("Work"));
    assert!(group_app_id("Dev").starts_with("AppGroupRs.Group."));
}
