#![cfg_attr(windows, windows_subsystem = "windows")]
//! Entry point: parse arguments, then take the fast helper path or become the resident instance.

use appgroup_rs::config::{embedded_app, ConfigBundle};
use appgroup_rs::launch::launch_all;
use appgroup_rs::model::GroupStore;
use appgroup_rs::paths::DataPaths;
use appgroup_rs::process::{self, ClickPoint, Command, Message, Outcome};
use windows::Win32::Foundation::POINT;
use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;

fn cursor() -> ClickPoint {
    let mut pt = POINT::default();
    // SAFETY: plain cursor query; must come first so the click position is accurate.
    unsafe {
        let _ = GetCursorPos(&mut pt);
    }
    ClickPoint { x: pt.x, y: pt.y }
}

fn message_for(command: &Command, at: ClickPoint) -> Option<Message> {
    match command {
        Command::ShowMain => Some(Message::ShowMain),
        Command::OpenGroup(group) => Some(Message::Popup { group: group.clone(), at }),
        Command::EditGroup(id) => Some(Message::ShowEdit { id: id.clone() }),
        _ => None,
    }
}

/// `LaunchAll` runs in this short-lived process and never needs the resident instance.
fn run_launch_all(command: &Command) -> Result<(), appgroup_rs::AppError> {
    let cfg = ConfigBundle::load_embedded()?;
    let paths = DataPaths::from_local_appdata(cfg.app.paths.clone())?;
    let store = GroupStore::load(&paths.groups_file())?;
    let group = match command {
        Command::LaunchAllByName(name) => store.find_by_name(name).map(|(_, g)| g),
        Command::LaunchAllById(id) => store.groups.get(id),
        _ => None,
    };
    if let Some(group) = group {
        launch_all(&cfg.app, group);
    }
    Ok(())
}

fn main() {
    // Physical cursor coordinates need DPI awareness before the first query
    appgroup_rs::ui_common::dpi::enable_per_monitor_v2();
    let at = cursor();
    let app = embedded_app();
    appgroup_rs::trace::init(&app.popup_view.trace_env);
    appgroup_rs::trace::mark_process_start("helper.created");
    appgroup_rs::trace::mark("helper.main");
    let command = process::cli::parse(std::env::args().skip(1), &app.cli);
    if matches!(command, Command::Help | Command::Version) {
        match ConfigBundle::load_embedded() {
            Ok(cfg) => drop(process::info::print(&command, &cfg.app, &cfg.locales)),
            Err(err) => eprintln!("{err}"),
        }
        return;
    }
    if matches!(command, Command::LaunchAllByName(_) | Command::LaunchAllById(_)) {
        if let Err(err) = run_launch_all(&command) {
            eprintln!("{err}");
        }
        return;
    }
    let message = message_for(&command, at);
    match process::forward_or_claim(&app.ipc, message.as_ref()) {
        Outcome::Forwarded => appgroup_rs::trace::mark("helper.forwarded"),
        Outcome::BecomeResident(guard) => {
            if let Err(err) = process::run_resident(guard, message) {
                eprintln!("{err}");
                std::process::exit(1);
            }
        }
        Outcome::Failed => std::process::exit(1),
    }
}
