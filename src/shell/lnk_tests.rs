use crate::shell::com::ComGuard;
use super::*;
use crate::popup::items::subgroup_name;
use std::path::Path;
use windows::core::{Interface, PCWSTR};
use windows::Win32::System::Com::{CoCreateInstance, IPersistFile, CLSCTX_INPROC_SERVER};
use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

fn write_test_lnk(path: &Path, target: &str, description: &str) {
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).unwrap();
        link.SetPath(PCWSTR(wide(target).as_ptr())).unwrap();
        link.SetDescription(PCWSTR(wide(description).as_ptr())).unwrap();
        link.SetArguments(PCWSTR(wide("--flag").as_ptr())).unwrap();
        let file: IPersistFile = link.cast().unwrap();
        file.Save(PCWSTR(wide(&path.to_string_lossy()).as_ptr()), true).unwrap();
    }
}

#[test]
fn read_back_description_target_and_args() {
    let _com = ComGuard::new();
    let dir = std::env::temp_dir().join(format!("agrs-lnk-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let lnk = dir.join("t.lnk");
    write_test_lnk(&lnk, r"C:\Windows\notepad.exe", "Dev - AppGroup Shortcut");
    let info = read_lnk(&lnk).unwrap();
    assert!(info.target.to_lowercase().ends_with("notepad.exe"), "{}", info.target);
    assert_eq!(info.args, "--flag");
    assert_eq!(subgroup_name(&info.description, "- AppGroup Shortcut").as_deref(), Some("Dev"));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn suffix_match_is_case_insensitive() {
    assert_eq!(subgroup_name("X - appgroup shortcut", "- AppGroup Shortcut").as_deref(), Some("X"));
    assert_eq!(subgroup_name("Notepad", "- AppGroup Shortcut"), None);
}
