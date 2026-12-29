//! The popup: pure layout/placement/animation logic plus the Win32 window that draws it with Direct2D.

pub mod actions;
pub mod anim;
pub mod animator;
pub mod draw;
pub mod draw_cache;
pub mod drop;
pub mod foreground;
pub mod guard;
mod host;
pub mod items;
pub mod layout;
pub mod loader;
mod manager;
mod manager_actions;
mod manager_build;
mod manager_dismiss;
mod manager_drop;
mod manager_open;
mod manager_peek;
mod manager_preview;
pub mod menu;
pub mod metrics;
pub mod monitor;
pub mod placement;
pub mod preview;
pub mod reorder;
pub mod search;
mod search_draw;
pub mod running_marks;
mod search_window;
mod field;
pub mod section_draw;
pub mod sections;
pub mod spec;
pub mod version_info;
pub mod window;
mod window_hover;
mod window_keys;
pub mod window_input;
pub mod window_press;
mod window_state;
pub(crate) mod window_types;

pub use host::LazyPopupHost;
pub use manager::{PopupManager, PopupOutcome};

#[cfg(test)]
mod items_tests;
#[cfg(test)]
mod layout_tests;
#[cfg(test)]
mod placement_tests;
#[cfg(test)]
mod reorder_tests;
#[cfg(test)]
mod present_tests;
#[cfg(test)]
mod readme_gif_tests;
#[cfg(test)]
mod readme_render_tests;
#[cfg(test)]
mod render_tests;
#[cfg(test)]
mod search_tests;
#[cfg(test)]
mod field_tests;
#[cfg(test)]
mod keys_tests;
#[cfg(test)]
mod running_tests;
#[cfg(test)]
mod field_window_tests;
#[cfg(test)]
pub(crate) mod test_window;
#[cfg(test)]
mod sections_tests;
