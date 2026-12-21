//! The popup: pure layout/placement/animation logic plus the Win32 window that draws it with Direct2D.

pub mod actions;
pub mod anim;
pub mod animator;
pub mod draw;
pub mod draw_cache;
pub mod foreground;
pub mod grayscale;
pub mod guard;
mod host;
pub mod items;
pub mod layout;
pub mod loader;
mod manager;
mod manager_actions;
mod manager_build;
mod manager_open;
pub mod menu;
pub mod metrics;
pub mod monitor;
pub mod placement;
pub mod reorder;
pub mod spec;
pub mod version_info;
pub mod window;
pub mod window_input;
pub mod window_state;

pub use host::LazyPopupHost;
pub use manager::{PopupManager, PopupOutcome};

#[cfg(test)]
mod items_tests;
#[cfg(test)]
mod layout_tests;
#[cfg(test)]
mod placement_tests;
#[cfg(test)]
mod present_tests;
#[cfg(test)]
mod render_tests;
