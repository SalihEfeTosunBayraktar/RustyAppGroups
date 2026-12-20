use super::error::win32_code;
use super::launcher::{ignore_cancel, location_args};
use super::*;
use crate::config::embedded_app;
use crate::model::{Group, PathData};

fn group_with(paths: &[(&str, Option<&str>)]) -> Group {
    let mut g = Group::named("G");
    for (p, args) in paths {
        g.path.insert((*p).into(), PathData { args: args.map(String::from), ..Default::default() });
    }
    g
}

#[test]
fn plan_skips_subgroups_and_keeps_args() {
    let g = group_with(&[("a.exe", Some("-x")), ("sub.lnk", None), ("b.exe", None)]);
    let plan = plan_launch_all(&g, |p| p == "sub.lnk");
    assert_eq!(plan, vec![("a.exe".into(), "-x".into()), ("b.exe".into(), String::new())]);
}

#[test]
fn working_dir_requires_existing_parent() {
    assert!(working_dir_for(r"C:\Windows\notepad.exe").is_some());
    assert!(working_dir_for(r"C:\NoSuchFolder\x.exe").is_none());
    assert!(working_dir_for(r"shell:AppsFolder\Pkg!App").is_none());
}

#[test]
fn cancelled_elevation_is_not_an_error() {
    let cancelled = Err(LaunchError::ShellExecute { path: "x".into(), code: 1223 });
    assert_eq!(ignore_cancel(cancelled, 1223), Ok(()));
    let other = Err(LaunchError::ShellExecute { path: "x".into(), code: 2 });
    assert!(ignore_cancel(other, 1223).is_err());
}

#[test]
fn win32_code_unwraps_hresult() {
    assert_eq!(win32_code(0x800704C7u32 as i32), 1223);
    assert_eq!(win32_code(5), 5);
}

#[test]
fn location_selects_files_but_opens_folders() {
    let cfg = &embedded_app().launch;
    assert_eq!(location_args(cfg, r"C:\Windows\notepad.exe"), Some(r#"/select,"C:\Windows\notepad.exe""#.into()));
    assert_eq!(location_args(cfg, r"C:\Windows"), None);
}

#[test]
fn empty_path_is_a_typed_error() {
    let cfg = &embedded_app().launch;
    assert_eq!(open(cfg, "", ""), Err(LaunchError::EmptyPath));
}

#[test]
fn missing_file_reports_windows_code() {
    let cfg = &embedded_app().launch;
    let err = open(cfg, r"C:\NoSuchFolder\nothing.exe", "").unwrap_err();
    assert!(err.code().is_some());
}

#[test]
fn group_shortcut_suffix_is_case_insensitive() {
    assert!(is_group_shortcut("X - appgroup shortcut", "- AppGroup Shortcut"));
    assert!(!is_group_shortcut("Notepad", "- AppGroup Shortcut"));
}
