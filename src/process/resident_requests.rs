//! Requests queued by the form windows (data changed, open another window, settings changed).

use windows::Win32::System::ProcessStatus::EmptyWorkingSet;
use windows::Win32::System::Threading::GetCurrentProcess;

use super::resident_events::ResidentApp;
use crate::autostart;
use crate::forms::requests;
use crate::forms::AppRequest;
use crate::model::{GroupStore, Settings};

impl ResidentApp {
    pub(super) fn on_requests(&mut self) {
        for request in requests::drain() {
            match request {
                AppRequest::DataChanged => self.on_data_changed(),
                AppRequest::OpenEditor(id) => self.with_windows(|w| w.show_editor(id.as_deref())),
                AppRequest::OpenSettings => self.with_windows(|w| w.show_settings()),
                AppRequest::OpenImport(source) => self.with_windows(|w| w.show_import(source)),
                AppRequest::SettingsChanged => self.on_settings_changed(),
                AppRequest::WindowClosed => self.on_window_closed(),
                AppRequest::PauseHotkeys(paused) => self.pause_hotkeys(paused),
            }
        }
    }

    fn with_windows(&self, f: impl FnOnce(&mut crate::app_windows::WindowsHost)) {
        if let Ok(mut host) = self.windows.try_borrow_mut() {
            f(&mut host);
        }
    }

    fn on_data_changed(&mut self) {
        crate::diagnostics::note("groups changed");
        if let Ok(store) = GroupStore::load(&self.paths.groups_file()) {
            self.store = store;
        }
        self.sync_tray();
        self.peek.set_groups(&self.store);
        self.sync_hotkeys();
        self.with_windows(|w| w.notify_data_changed());
    }

    fn on_settings_changed(&mut self) {
        crate::diagnostics::note("settings changed");
        self.settings = Settings::load(&self.paths.settings_file()).unwrap_or_default();
        self.sync_tray();
        if let Ok(exe) = std::env::current_exe() {
            let _ = autostart::reconcile_resident(&self.cfg.app, &exe, self.settings.run_at_startup);
        }
        self.router.popup.reset();
        self.watch_updates();
        self.peek.set_enabled(self.settings.enable_taskbar_peek);
        self.with_windows(|w| {
            w.apply_theme();
            // The release line follows its setting
            w.notify_data_changed();
        });
    }

    /// Once the last form window is gone, hand its pages back to the OS.
    fn on_window_closed(&mut self) {
        // An editor closed while it was recording a shortcut
        self.pause_hotkeys(false);
        let any = self.windows.try_borrow_mut().map(|mut w| w.any_open()).unwrap_or(true);
        if !any && self.cfg.app.forms.trim_after_close {
            // SAFETY: Pseudo handle of our own process.
            unsafe {
                let _ = EmptyWorkingSet(GetCurrentProcess());
            }
        }
    }
}
