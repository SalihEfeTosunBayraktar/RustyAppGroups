//! Main tray icon and per-group tray icons.

mod icon;
mod manager;
mod menu;
mod notify;
mod plan;

pub use manager::{TrayEvent, TrayManager, WM_TRAY};
pub use menu::{action_for, entries as menu_entries, group_items, main_items, track, TrayAction};
pub use plan::{clamp_tip, desired_entries, diff, group_id_for_uid, TrayEntry, TrayOp};

#[cfg(test)]
mod plan_tests;
