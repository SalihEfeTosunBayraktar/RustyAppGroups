//! Owns the live tray icons and keeps them in step with the desired entries.

use std::collections::{BTreeMap, HashMap};

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{WM_APP, WM_CONTEXTMENU, WM_LBUTTONDBLCLK, WM_LBUTTONUP, WM_RBUTTONUP};

use super::icon::{load_app_icon, load_group_icon, OwnedIcon};
use super::notify;
use super::plan::{diff, TrayEntry, TrayOp};
use crate::config::TrayConfig;

/// Callback message the shell posts for tray interaction.
pub const WM_TRAY: u32 = WM_APP + 1;

/// A tray interaction, decoded from the callback `lParam`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayEvent {
    Click,
    DoubleClick,
    Menu,
}

impl TrayEvent {
    pub fn from_lparam(lparam: isize) -> Option<Self> {
        match (lparam & 0xFFFF) as u32 {
            WM_LBUTTONUP => Some(Self::Click),
            WM_LBUTTONDBLCLK => Some(Self::DoubleClick),
            WM_RBUTTONUP | WM_CONTEXTMENU => Some(Self::Menu),
            _ => None,
        }
    }
}

pub struct TrayManager {
    hwnd: HWND,
    cfg: TrayConfig,
    current: BTreeMap<u32, TrayEntry>,
    icons: HashMap<u32, OwnedIcon>,
}

impl TrayManager {
    pub fn new(hwnd: HWND, cfg: TrayConfig) -> Self {
        Self { hwnd, cfg, current: BTreeMap::new(), icons: HashMap::new() }
    }

    pub fn is_main(&self, uid: u32) -> bool {
        uid == self.cfg.main_icon_id
    }

    fn load(&self, entry: &TrayEntry) -> OwnedIcon {
        if self.is_main(entry.uid) {
            load_app_icon(self.cfg.main_icon_resource_id)
        } else {
            load_group_icon(entry.icon_path.as_deref())
        }
    }

    /// Applies the minimal add/modify/remove operations to reach `desired`.
    pub fn sync(&mut self, desired: &[TrayEntry]) {
        for op in diff(&self.current, desired) {
            match op {
                TrayOp::Remove(uid) => {
                    notify::delete(self.hwnd, uid);
                    self.current.remove(&uid);
                    self.icons.remove(&uid);
                }
                TrayOp::Add(entry) => self.apply(entry, true),
                TrayOp::Modify(entry) => self.apply(entry, false),
            }
        }
    }

    fn apply(&mut self, entry: TrayEntry, add: bool) {
        let icon = self.load(&entry);
        let ok = if add {
            notify::add(self.hwnd, entry.uid, icon.handle, &entry.tip, WM_TRAY)
        } else {
            notify::modify(self.hwnd, entry.uid, icon.handle, &entry.tip, WM_TRAY)
        };
        if ok {
            self.icons.insert(entry.uid, icon);
            self.current.insert(entry.uid, entry);
        }
    }

    /// Explorer restarted (`TaskbarCreated`): register every icon again.
    pub fn re_add_all(&mut self) {
        for (uid, entry) in &self.current {
            if let Some(icon) = self.icons.get(uid) {
                notify::add(self.hwnd, *uid, icon.handle, &entry.tip, WM_TRAY);
            }
        }
    }
}

impl Drop for TrayManager {
    fn drop(&mut self) {
        for uid in self.current.keys() {
            notify::delete(self.hwnd, *uid);
        }
    }
}

#[cfg(test)]
#[path = "manager_tests.rs"]
mod manager_tests;
