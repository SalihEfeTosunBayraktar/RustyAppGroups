//! Resident instance: loads data, creates the hidden window and runs the message loop.

use windows::Win32::UI::WindowsAndMessaging::{DispatchMessageW, GetMessageW, TranslateMessage, MSG};

use super::ipc::{send_payload, InstanceGuard};
use super::message::Message;
use super::resident_events::ResidentApp;
use super::window;
use crate::autostart;
use crate::config::ConfigBundle;
use crate::model::{set_aside_if_damaged, GroupStore, Settings};
use crate::paths::DataPaths;
use crate::AppError;

/// Becomes the resident instance. `first` is handled once the window exists.
pub fn run_resident(_guard: InstanceGuard, first: Option<Message>) -> Result<(), AppError> {
    let cfg = ConfigBundle::load_embedded()?;
    let paths = DataPaths::from_local_appdata(cfg.app.paths.clone())?;
    paths.ensure_dirs()?;
    set_aside_if_damaged(&paths.settings_file(), |t| Settings::from_json_str(t).is_ok());
    set_aside_if_damaged(&paths.groups_file(), |t| GroupStore::from_json_str(t).is_ok());
    let settings = Settings::load(&paths.settings_file())?;
    crate::group_ops::rename_apps::migrate_saved(&paths);
    let store = GroupStore::load(&paths.groups_file())?;
    if let Ok(exe) = std::env::current_exe() {
        let _ = autostart::reconcile_resident(&cfg.app, &exe, settings.run_at_startup);
    }
    // Without a groups file nothing is known to be unused (a set-aside file may be repaired later)
    if paths.groups_file().exists() {
        crate::group_ops::prune::prune_start_shortcuts(&paths, &store);
    }
    crate::diagnostics::note(&format!("started with {} groups", store.groups.len()));
    let ipc = cfg.app.ipc.clone();
    let hwnd = window::create(&ipc.window_class, Box::new(ResidentApp::new(cfg, paths, settings, store)))?;
    if let Some(message) = first {
        // Handled through the same path as a forwarded request
        send_payload(hwnd, &message.encode(&ipc), ipc.copydata_id, ipc.send_timeout_ms);
    }
    message_loop();
    Ok(())
}

fn message_loop() {
    let mut msg = MSG::default();
    // SAFETY: standard Win32 message loop on the creating thread.
    unsafe {
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}
