use std::collections::BTreeSet;
use std::path::PathBuf;

use super::facts::{command_exe, kind};
use super::quote::{parameters, quote};
use super::support::{support, AppKind, Facts, Support, What};
use crate::shell::lnk::LnkInfo;

fn set(items: &[&str]) -> BTreeSet<String> {
    items.iter().map(|s| (*s).to_string()).collect()
}

fn program() -> AppKind {
    AppKind::Program { exe: r"C:\a\app.exe".into(), args: String::new(), dir: None }
}

fn files(exts: &[&str]) -> What {
    What { exts: set(exts), folder: false }
}

#[test]
fn declared_types_decide_and_silence_is_unknown() {
    let editor = Facts { declared: Some(set(&[".txt", ".md"])), ..Facts::default() };
    let tool = Facts::default();
    assert_eq!(support(&program(), &editor, &files(&[".txt"])), Support::Can);
    assert_eq!(support(&program(), &editor, &files(&[".png"])), Support::Cannot);
    assert_eq!(support(&program(), &tool, &files(&[".png"])), Support::Unknown);
    let offered = Facts { handles: set(&[".png"]), ..Facts::default() };
    assert_eq!(support(&program(), &offered, &files(&[".png"])), Support::Can);
    let both = Facts { handles: set(&[".png"]), ..editor.clone() };
    assert_eq!(support(&program(), &both, &files(&[".png"])), Support::Can, "offered beats not declared");
    assert_eq!(support(&AppKind::Refused, &offered, &files(&[".png"])), Support::Cannot);
}

#[test]
fn several_files_need_all_of_them() {
    let editor = Facts { declared: Some(set(&[".txt", ".md"])), ..Facts::default() };
    assert_eq!(support(&program(), &editor, &files(&[".txt", ".md"])), Support::Can);
    assert_eq!(support(&program(), &editor, &files(&[".txt", ".png"])), Support::Cannot);
    let offered = Facts { handles: set(&[".png"]), ..Facts::default() };
    assert_eq!(support(&program(), &offered, &files(&[".png", ".txt"])), Support::Unknown);
}

#[test]
fn folders_count_only_for_apps_that_say_so() {
    let folder = What { exts: BTreeSet::new(), folder: true };
    let ide = Facts { folders: true, declared: Some(set(&[".rs"])), ..Facts::default() };
    assert_eq!(support(&program(), &ide, &folder), Support::Can);
    let editor = Facts { declared: Some(set(&[".txt"])), ..Facts::default() };
    assert_eq!(support(&program(), &editor, &folder), Support::Unknown);
}

#[test]
fn a_packaged_app_without_types_cannot() {
    let calc = Facts { declared: Some(BTreeSet::new()), ..Facts::default() };
    let kind = AppKind::Packaged { aumid: "Calc_1!App".into() };
    assert_eq!(support(&kind, &calc, &files(&[".png"])), Support::Cannot);
}

#[test]
fn arguments_survive_the_windows_splitting_rules() {
    assert_eq!(quote(r"C:\My Files\a b.txt"), r#""C:\My Files\a b.txt""#);
    assert_eq!(quote(r"D:\"), r#""D:\\""#);
    assert_eq!(quote(r#"a\"b"#), r#""a\\\"b""#);
    let hostile = [r"C:\x\a&calc.txt", r"C:\x\%PATH% ^|.txt", r"C:\x\-rf ;.txt"].map(PathBuf::from);
    let line = parameters("--new-window", &hostile, 32_000).unwrap();
    assert_eq!(split(&line), ["--new-window", r"C:\x\a&calc.txt", r"C:\x\%PATH% ^|.txt", r"C:\x\-rf ;.txt"]);
    assert_eq!(split(&parameters("", &[PathBuf::from(r"D:\")], 100).unwrap()), [r"D:\"]);
    assert_eq!(parameters("", &hostile, 20), None, "too long for Windows");
}

/// What Windows itself makes of the line.
fn split(line: &str) -> Vec<String> {
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{LocalFree, HLOCAL};
    use windows::Win32::UI::Shell::CommandLineToArgvW;
    let wide: Vec<u16> = format!("p.exe {line}").encode_utf16().chain([0]).collect();
    let mut count = 0;
    // SAFETY: NUL-terminated line; the returned block is freed after copying.
    unsafe {
        let argv = CommandLineToArgvW(PCWSTR(wide.as_ptr()), &mut count);
        let out = (1..count as usize).map(|i| (*argv.add(i)).to_string().unwrap()).collect();
        let _ = LocalFree(HLOCAL(argv.cast()));
        out
    }
}

#[test]
fn shells_links_and_documents_never_take_files() {
    let refused = vec!["cmd.exe".to_string(), "powershell.exe".to_string()];
    let none = |_: &std::path::Path| None;
    for path in [r"C:\Windows\System32\cmd.exe", r"C:\x\POWERSHELL.EXE", r"C:\x\run.bat", r"C:\x\site.url", r"C:\x\doc.pdf"] {
        assert_eq!(kind(path, "", &refused, none), AppKind::Refused, "{path}");
    }
    let to_cmd = |_: &std::path::Path| Some(LnkInfo { target: r"C:\Windows\System32\cmd.exe".into(), args: "/c x".into(), ..LnkInfo::default() });
    assert_eq!(kind(r"C:\x\tool.lnk", "", &refused, to_cmd), AppKind::Refused);
    let link = |_: &std::path::Path| Some(LnkInfo { target: r"C:\a\app.exe".into(), args: "--a".into(), ..LnkInfo::default() });
    let got = kind(r"C:\x\app.lnk", "--b", &refused, link);
    assert_eq!(got, AppKind::Program { exe: r"C:\a\app.exe".into(), args: "--a --b".into(), dir: None });
    assert_eq!(kind("shell:AppsFolder\\Fam_x!App", "", &refused, none), AppKind::Packaged { aumid: "Fam_x!App".into() });
}

#[test]
fn the_program_of_a_shell_command() {
    assert_eq!(command_exe(r#""C:\Program Files\V\vlc.exe" "%1""#), Some("vlc.exe".into()));
    assert_eq!(command_exe(r"C:\Program Files\x\Y.EXE %1"), Some("y.exe".into()));
    assert_eq!(command_exe("%1 /S"), None);
}

#[test]
fn explorer_takes_folders_and_nothing_else() {
    let explorer = kind(r"C:\Windows\explorer.exe", "", &[], |_| None);
    let facts = super::facts::declared(&explorer);
    assert_eq!(support(&explorer, &facts, &files(&[".bat"])), Support::Cannot);
    assert_eq!(support(&explorer, &facts, &What { exts: BTreeSet::new(), folder: true }), Support::Can);
    assert_eq!(super::facts::handler_name(&explorer), None);
}

/// Reads this machine's registry: `cargo test real_openers -- --ignored --nocapture`.
#[test]
#[ignore = "reads the machine's file associations"]
fn real_openers() {
    let _com = crate::shell::com::ComGuard::new();
    for (path, ext) in [(r"C:\Windows\System32\notepad.exe", ".png"), (r"C:\Windows\System32\mspaint.exe", ".png"), (r"C:\Windows\regedit.exe", ".png")] {
        let kind = kind(path, "", &[], |_| None);
        let mut facts = super::facts::declared(&kind);
        let offered = super::facts::handlers(ext);
        if offered.contains(&super::facts::handler_name(&kind).unwrap()) {
            facts.handles.insert(ext.into());
        }
        println!("{path} {ext}: {:?} declared {:?} offered {offered:?}", support(&kind, &facts, &files(&[ext])), facts.declared.map(|d| d.len()));
    }
    for aumid in ["Microsoft.WindowsNotepad_8wekyb3d8bbwe!App", "Microsoft.WindowsCalculator_8wekyb3d8bbwe!App", "Microsoft.Paint_8wekyb3d8bbwe!App"] {
        let kind = AppKind::Packaged { aumid: aumid.into() };
        let facts = super::facts::declared(&kind);
        println!("{aumid} .png: {:?}", support(&kind, &facts, &files(&[".png"])));
    }
}
