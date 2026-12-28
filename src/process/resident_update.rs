//! The resident's side of the newer-release notice (Q44): when to check, off the UI thread.

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{KillTimer, PostMessageW, SetTimer, WM_APP, WM_TIMER};

use super::resident_events::ResidentApp;
use crate::update;

const UPDATE_TIMER: usize = 0x5550;
const WM_UPDATE_CHECKED: u32 = WM_APP + 0x71;
const MS_PER_MINUTE: u32 = 60_000;

impl ResidentApp {
    /// At start and after a settings change. With the setting off there is no timer and no call;
    /// isolated test instances never ask either.
    pub(super) fn watch_updates(&mut self) {
        let on = self.settings.notify_new_version && std::env::var_os(&self.cfg.app.ipc.isolate_env).is_none();
        // SAFETY: A timer on our own window.
        unsafe {
            if on {
                SetTimer(self.hwnd, UPDATE_TIMER, self.cfg.app.updates.tick_minutes * MS_PER_MINUTE, None);
            } else {
                let _ = KillTimer(self.hwnd, UPDATE_TIMER);
            }
        }
        if on {
            self.check_updates();
        }
    }

    fn check_updates(&self) {
        let agent = self.cfg.app.app.app_name.clone();
        let fetch = move |cfg: &crate::config::UpdateConfig| update::fetch_latest(cfg, &agent);
        let enabled = self.settings.notify_new_version;
        let Some(work) = update::begin(enabled, self.paths.clone(), self.cfg.app.updates.clone(), update::now(), fetch) else { return };
        let hwnd = self.hwnd.0 as isize;
        std::thread::spawn(move || {
            work();
            // SAFETY: Posting to our own window; fails harmlessly once it is gone.
            unsafe {
                let _ = PostMessageW(HWND(hwnd as *mut _), WM_UPDATE_CHECKED, None, None);
            }
        });
    }

    /// The daily tick and the end of a check.
    pub(super) fn handle_update_message(&mut self, msg: u32, timer: usize) -> bool {
        match msg {
            WM_TIMER if timer == UPDATE_TIMER => self.check_updates(),
            WM_UPDATE_CHECKED => {
                if let Ok(host) = self.windows.try_borrow() {
                    host.notify_data_changed();
                }
            }
            _ => return false,
        }
        true
    }
}
