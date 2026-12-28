use std::path::Path;

use super::running_marks::{decide, find, Click, Item};
use crate::running::RunningApp;
use crate::shell::lnk::LnkInfo;

fn item(path: &str, args: &str) -> Item {
    Item { path: path.into(), args: args.into(), subgroup: false }
}

fn window(hwnd: isize, exe: &str, aumid: Option<&str>) -> (isize, RunningApp) {
    (hwnd, RunningApp { title: "w".into(), exe: exe.into(), aumid: aumid.map(Into::into), packaged: false })
}

const CHROME: &str = r"C:\Apps\Chrome\chrome.exe";
const EDITOR: &str = r"C:\Apps\Editor\editor.exe";

fn no_links(_: &Path) -> Option<LnkInfo> {
    None
}

fn matched(items: &[Item], windows: &[(isize, RunningApp)], read: impl Fn(&Path) -> Option<LnkInfo>) -> Vec<(String, isize)> {
    find(items, windows, &["pythonw.exe".into()], read)
}

#[test]
fn the_first_window_in_z_order_is_taken() {
    let windows = [window(1, r"C:\x.exe", None), window(2, EDITOR, None), window(3, EDITOR, None)];
    assert_eq!(matched(&[item(EDITOR, ""), item(CHROME, "")], &windows, no_links), [(EDITOR.to_string(), 2)]);
}

#[test]
fn own_arguments_and_shared_exes_are_never_matched() {
    let windows = [window(1, CHROME, None)];
    assert!(matched(&[item(CHROME, "--profile-directory=Two")], &windows, no_links).is_empty());
    let both = [item(CHROME, ""), item(r"C:\l\work.lnk", "")];
    let read = |_: &Path| Some(LnkInfo { target: CHROME.into(), args: "--profile-directory=Two".into(), ..LnkInfo::default() });
    assert!(matched(&both, &windows, read).is_empty(), "the plain item could be the other profile");
    let plain = |_: &Path| Some(LnkInfo { target: CHROME.into(), ..LnkInfo::default() });
    assert_eq!(matched(&[item(r"C:\l\chrome.lnk", "")], &windows, plain).len(), 1);
}

#[test]
fn packaged_apps_match_by_their_id_and_web_apps_are_not_the_browser() {
    let windows = [window(1, CHROME, Some("Chrome._crx_abc")), window(2, r"C:\host.exe", Some("Calc_1!App"))];
    let read = |_: &Path| Some(LnkInfo { target: r"C:\Windows\explorer.exe".into(), args: r"shell:AppsFolder\Calc_1!App".into(), ..LnkInfo::default() });
    let found = matched(&[item(CHROME, ""), item(r"C:\l\calc.lnk", "")], &windows, read);
    assert_eq!(found, [(r"C:\l\calc.lnk".to_string(), 2)]);
}

#[test]
fn hosts_and_subgroups_have_no_window() {
    let windows = [window(1, r"C:\Py\pythonw.exe", None), window(2, EDITOR, None)];
    let group = Item { subgroup: true, ..item(EDITOR, "") };
    assert!(matched(&[item(r"C:\Py\pythonw.exe", ""), group], &windows, no_links).is_empty());
}

#[test]
fn a_click_switches_and_a_new_instance_starts() {
    assert_eq!(decide(Some(7), false), Click::Activate(7));
    assert_eq!(decide(Some(7), true), Click::Start);
    assert_eq!(decide(None, false), Click::Start);
}
