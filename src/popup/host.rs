//! The resident's popup host: creates the `PopupManager` (D2D/DirectWrite factories, COM) on the
//! first request, so an idle resident never pays for the popup.

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};

use super::manager::{PopupManager, PopupOutcome};
use crate::config::ConfigBundle;
use crate::model::Settings;
use crate::paths::DataPaths;
use crate::process::{ClickPoint, PopupHost};

pub struct LazyPopupHost {
    cfg: ConfigBundle,
    paths: DataPaths,
    controller: HWND,
    manager: Option<PopupManager>,
}

impl LazyPopupHost {
    pub fn new(cfg: ConfigBundle, paths: DataPaths) -> Self {
        Self { cfg, paths, controller: HWND::default(), manager: None }
    }

    /// The resident window that receives the popup's wake-up messages.
    pub fn set_controller(&mut self, hwnd: HWND) {
        self.controller = hwnd;
        if let Some(m) = self.manager.as_mut() {
            m.set_controller(hwnd);
        }
    }

    fn manager(&mut self) -> Option<&mut PopupManager> {
        if self.manager.is_none() {
            let settings = Settings::load(&self.paths.settings_file()).unwrap_or_default();
            match PopupManager::new(self.cfg.clone(), self.paths.clone(), settings) {
                Ok(mut m) => {
                    m.set_controller(self.controller);
                    self.manager = Some(m);
                }
                Err(e) => crate::diagnostics::note(&format!("popup init: {e}")),
            }
        }
        self.manager.as_mut()
    }

    /// Drops the manager so the next popup picks up changed settings.
    pub fn reset(&mut self) {
        self.manager = None;
    }

    /// Popup messages sent to the controller; `None` when `msg` is not one of them.
    pub fn handle_message(&mut self, msg: u32, wparam: WPARAM, lparam: LPARAM) -> Option<Option<PopupOutcome>> {
        self.manager.as_mut()?.handle_message(msg, wparam, lparam)
    }
}

impl crate::peek::PeekTarget for LazyPopupHost {
    fn peek_status(&self) -> (bool, bool) {
        self.manager.as_ref().map_or((false, false), PopupManager::peek_status)
    }

    fn peek(&mut self, group: &str, at: (i32, i32)) {
        if let Some(m) = self.manager() {
            m.peek(group, at);
        }
    }

    fn hide_peek(&mut self) {
        if let Some(m) = self.manager.as_mut() {
            m.hide_peek();
        }
    }
}

impl PopupHost for LazyPopupHost {
    fn show_popup_centered(&mut self, group: &str) {
        if let Some(m) = self.manager() {
            m.show_popup_centered(group);
        }
    }

    fn show_popup(&mut self, group: &str, at: ClickPoint) {
        if let Some(m) = self.manager() {
            m.show_popup(group, at);
        }
    }
}
