//! The resident's side of the shortcut keys: register, follow changes, open the popup.

use std::time::SystemTime;

use windows::Win32::Foundation::{HWND, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::WM_HOTKEY;

use super::hotkeys::WindowHotkeys;
use super::resident_events::ResidentApp;
use super::router::PopupHost;
use super::store_watch::{self, WM_STORE_CHANGED};
use crate::diagnostics::note;
use crate::model::GroupStore;

impl ResidentApp {
    /// Registers the current groups' keys. Isolated test instances never take the user's keys.
    pub(super) fn sync_hotkeys(&mut self) {
        if std::env::var_os(&self.cfg.app.ipc.isolate_env).is_some() {
            return;
        }
        let mut api = WindowHotkeys(self.hwnd);
        if self.hotkeys_paused {
            self.hotkeys.release(&mut api);
            return;
        }
        self.hotkeys.sync(&self.store, &mut api);
        if let Ok(mut windows) = self.windows.try_borrow_mut() {
            windows.set_refused_shortcuts(self.hotkeys.refused().to_vec());
        }
        if !self.hotkeys.refused().is_empty() {
            note(&format!("shortcut keys held by another program: {}", self.hotkeys.refused().len()));
        }
        if !self.watching && self.store.groups.values().any(|g| g.shortcut().is_some()) {
            self.store_stamp = self.groups_stamp();
            self.watching = store_watch::watch(self.paths.root(), self.hwnd);
        }
    }

    /// An editor records a key: our own registrations must not swallow it.
    pub(super) fn pause_hotkeys(&mut self, paused: bool) {
        if self.hotkeys_paused != paused {
            self.hotkeys_paused = paused;
            self.sync_hotkeys();
        }
    }

    fn groups_stamp(&self) -> Option<SystemTime> {
        std::fs::metadata(self.paths.groups_file()).and_then(|m| m.modified()).ok()
    }

    /// Something in the data folder changed; only a new `appgroups.json` matters.
    fn on_store_changed(&mut self) {
        let stamp = self.groups_stamp();
        if stamp == self.store_stamp {
            return;
        }
        self.store_stamp = stamp;
        if let Ok(store) = GroupStore::load(&self.paths.groups_file()) {
            self.store = store;
            self.sync_tray();
            self.peek.set_groups(&self.store);
            self.sync_hotkeys();
        }
    }

    /// A pressed shortcut key or a changed data folder.
    pub(super) fn handle_hotkey_message(&mut self, msg: u32, wparam: WPARAM) -> bool {
        match msg {
            WM_HOTKEY => {
                if let Some(group) = self.hotkeys.group(wparam.0 as i32).map(str::to_string) {
                    self.router.popup.show_popup_centered(&group);
                }
            }
            WM_STORE_CHANGED => self.on_store_changed(),
            _ => return false,
        }
        true
    }

    pub(super) fn attach_hotkeys(&mut self, hwnd: HWND) {
        self.hwnd = hwnd;
        self.sync_hotkeys();
    }
}
