use std::path::Path;

use super::com::ComGuard;
use super::pinned::*;

fn make_lnk(path: &Path, args: &str) {
    use windows::core::{Interface, PCWSTR};
    use windows::Win32::System::Com::{CoCreateInstance, IPersistFile, CLSCTX_INPROC_SERVER};
    use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
    let w = |s: &str| -> Vec<u16> { s.encode_utf16().chain(std::iter::once(0)).collect() };
    // SAFETY: Test-thread STA COM use on a temp file.
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).unwrap();
        link.SetPath(PCWSTR(w(r"C:\Windows\System32\notepad.exe").as_ptr())).unwrap();
        link.SetArguments(PCWSTR(w(args).as_ptr())).unwrap();
        link.cast::<IPersistFile>().unwrap().Save(PCWSTR(w(&path.to_string_lossy()).as_ptr()), true).unwrap();
    }
}

#[test]
fn args_need_the_quoted_name() {
    assert!(args_match("\"Dev\"", "Dev"));
    assert!(args_match("--x \"Dev\"", "Dev"));
    assert!(!args_match("\"Dev2\"", "Dev"));
    assert!(!args_match("Dev", "Dev"));
}

#[test]
fn finds_pinned_shortcut_and_swaps_its_icon() {
    let _com = ComGuard::new();
    let dir = std::env::temp_dir().join(format!("appgroup-rs-pinned-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    make_lnk(&dir.join("Other.lnk"), "\"Other\"");
    make_lnk(&dir.join("Dev.lnk"), "\"Dev\"");
    let found = find_pinned(&dir, "Dev").unwrap();
    assert_eq!(found.file_name().unwrap(), "Dev.lnk");
    assert!(find_pinned(&dir, "Missing").is_none());
    let icon = Path::new(r"C:\Windows\System32\shell32.dll");
    set_icon(&found, icon).unwrap();
    let info = super::lnk::read_lnk(&found).unwrap();
    assert_eq!(info.icon_path.to_lowercase(), icon.to_string_lossy().to_lowercase());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn point_icon_notifies_only_the_changed_shortcut_and_skips_when_unchanged() {
    let _com = ComGuard::new();
    let dir = std::env::temp_dir().join(format!("appgroup-rs-point-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let lnk = dir.join("Dev.lnk");
    make_lnk(&lnk, "\"Dev\"");
    let icon = Path::new(r"C:\Windows\System32\shell32.dll");
    let mut notified: Vec<std::path::PathBuf> = Vec::new();
    assert!(point_icon(&lnk, icon, &mut |p| notified.push(p.to_path_buf())).unwrap());
    assert_eq!(notified, vec![lnk.clone()]);
    let written = std::fs::metadata(&lnk).unwrap().modified().unwrap();
    // Re-opening with the same icon must not rewrite the file nor notify the shell again.
    assert!(!point_icon(&lnk, icon, &mut |p| notified.push(p.to_path_buf())).unwrap());
    assert_eq!(notified.len(), 1);
    assert_eq!(std::fs::metadata(&lnk).unwrap().modified().unwrap(), written);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn own_exe_is_recognised_by_file_name() {
    assert!(targets_exe(r"C:\x\target\release\RustyAppGroups.exe", "rustyappgroups.exe"));
    assert!(!targets_exe(r"C:\Program Files\AppGroup\AppGroup.exe", "RustyAppGroups.exe"));
}
