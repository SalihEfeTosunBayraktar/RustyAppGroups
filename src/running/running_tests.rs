use super::{dedupe, list, RunningApp};
use crate::config::embedded_app;

fn app(title: &str, exe: &str, aumid: Option<&str>, packaged: bool) -> RunningApp {
    RunningApp { title: title.into(), exe: exe.into(), aumid: aumid.map(str::to_string), packaged }
}

const FRAME: &str = r"C:\Windows\System32\ApplicationFrameHost.exe";

#[test]
fn dedupe_keeps_one_row_per_exe_or_package_sorted_by_title() {
    let apps = vec![
        app("b - Notepad", r"C:\Windows\notepad.exe", None, false),
        app("a - Notepad", r"C:\WINDOWS\NOTEPAD.EXE", None, false),
        app("Calculator", FRAME, Some("Microsoft.WindowsCalculator_8wekyb3d8bbwe!App"), true),
        app("Settings", FRAME, Some("windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel"), true),
        app("Discord", r"C:\U\Discord\app-1.0.9\Discord.exe", Some("com.squirrel.Discord.Discord"), false),
    ];
    let titles: Vec<String> = dedupe(apps).into_iter().map(|a| a.title).collect();
    assert_eq!(titles, ["b - Notepad", "Calculator", "Discord", "Settings"]);
}

#[test]
fn packaged_apps_show_their_apps_folder_name_and_search_matches_title_or_path() {
    let calc = app("Calculator", FRAME, Some("Microsoft.WindowsCalculator_8wekyb3d8bbwe!App"), true);
    assert_eq!(calc.display_path(), r"shell:AppsFolder\Microsoft.WindowsCalculator_8wekyb3d8bbwe!App");
    let discord = app("Discord", r"C:\U\Discord\app-1.0.9\Discord.exe", Some("com.squirrel.Discord.Discord"), false);
    assert_eq!(discord.display_path(), r"C:\U\Discord\app-1.0.9\Discord.exe", "classic apps launch their exe");
    assert!(calc.matches("calc") && calc.matches("  ") && calc.matches("windowscalc"));
    assert!(discord.matches("APP-1.0") && !discord.matches("notepad"));
}

#[test]
fn enumeration_lists_real_paths_and_never_this_test_process() {
    let me = std::env::current_exe().unwrap().to_string_lossy().to_lowercase();
    let apps = list(&embedded_app().picker);
    assert!(apps.iter().all(|a| !a.title.is_empty() && !a.exe.is_empty() && a.exe.to_lowercase() != me));
    assert!(apps.iter().filter(|a| a.packaged).all(|a| a.aumid.is_some()));
}

#[test]
fn friendly_names_come_from_the_exe_description_and_fall_back_to_the_title() {
    let _com = crate::shell::com::ComGuard::new();
    let notepad = app("C:\\x - cmd", r"C:\Windows\System32\cmd.exe", None, false);
    assert!(super::names::friendly(&notepad).to_lowercase().contains("command processor"));
    let ghost = app("Window title", r"C:\no\such.exe", Some("No.Such_app!App"), true);
    assert_eq!(super::names::friendly(&ghost), "Window title");
    assert_eq!(super::names::of_aumid("No.Such_app!App"), None);
}
