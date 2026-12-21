//! Item -> app identity (exe, AUMID, resolved .lnk) and picking that app's running windows.

use super::matching::{select, Found};
use super::target::{of_path, Target};
use crate::running::RunningApp;
use crate::shell::lnk::LnkInfo;

const CLAUDE: &str = "AnthropicPBC.Claude_fnn82j28hfe8t!Claude";

fn lnk(target: &str, args: &str) -> impl Fn(&std::path::Path) -> Option<LnkInfo> {
    let info = LnkInfo { target: target.into(), args: args.into(), ..Default::default() };
    move |_| Some(info.clone())
}

fn app(exe: &str, aumid: Option<&str>, title: &str) -> RunningApp {
    RunningApp { title: title.into(), exe: exe.into(), aumid: aumid.map(Into::into), packaged: aumid.is_some() }
}

fn exe(path: &str) -> Target {
    Target { exe: Some(path.into()), aumid: None }
}

#[test]
fn target_of_exe_apps_folder_and_shortcuts() {
    let none = |_: &std::path::Path| None;
    assert_eq!(of_path(r"C:\A\app.exe", none), exe(r"C:\A\app.exe"));
    assert_eq!(of_path(&format!("shell:AppsFolder\\{CLAUDE}"), none).aumid.as_deref(), Some(CLAUDE));
    let packaged = of_path(r"C:\S\Claude.lnk", lnk(r"C:\Windows\explorer.exe", &format!("shell:AppsFolder\\{CLAUDE}")));
    assert_eq!(packaged, Target { exe: None, aumid: Some(CLAUDE.into()) });
    assert_eq!(of_path(r"C:\S\Code.lnk", lnk(r"C:\VS\Code.exe", "--new-window")), exe(r"C:\VS\Code.exe"));
}

#[test]
fn target_is_empty_for_folders_urls_and_explorer_with_arguments() {
    assert!(of_path(r"C:\S\Docs.lnk", lnk(r"C:\Windows\explorer.exe", r"C:\Docs")).is_empty());
    assert!(of_path(r"C:\S\Site.lnk", lnk("https://example.org", "")).is_empty());
    assert!(of_path(r"C:\Docs", |_: &std::path::Path| None).is_empty());
    assert!(of_path(r"C:\S\broken.lnk", |_: &std::path::Path| None).is_empty());
}

#[test]
fn select_matches_exe_case_insensitively_and_versioned_siblings() {
    let windows = vec![
        (1, app(r"c:\users\u\appdata\local\discord\app-1.0.10\discord.exe", None, "Discord")),
        (2, app(r"C:\Windows\notepad.exe", None, "Notes")),
        (3, app(r"C:\USERS\U\AppData\Local\Discord\app-1.0.10\Discord.exe", None, "Call")),
        (4, app(r"C:\Other\app-1.0.10\Discord.exe", None, "Fake")),
    ];
    let found = select(&exe(r"C:\Users\u\AppData\Local\Discord\app-1.0.9\Discord.exe"), &windows, 8);
    assert_eq!(found, vec![Found { hwnd: 1, title: "Discord".into() }, Found { hwnd: 3, title: "Call".into() }]);
}

#[test]
fn select_matches_packaged_apps_by_aumid_and_respects_max() {
    let host = r"C:\Program Files\WindowsApps\AnthropicPBC.Claude_1.2.3.0_x64__fnn82j28hfe8t\app\Claude.exe";
    let windows: Vec<(isize, RunningApp)> = (0..5).map(|i| (i, app(host, Some(&CLAUDE.to_lowercase()), "Chat"))).collect();
    let target = Target { exe: None, aumid: Some(CLAUDE.into()) };
    assert_eq!(select(&target, &windows, 3).len(), 3);
    assert!(select(&Target::default(), &windows, 3).is_empty());
}
