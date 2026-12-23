//! Shared toolkit of the main window, editor, settings and import dialogs: declarative nodes,
//! layout, pointer/text interaction, Direct2D rendering and the Win32 window host.

pub mod band_drag;
mod effects;
pub mod frame;
pub mod images;
pub mod input;
mod keys;
pub mod layout;
pub mod native;
pub mod ole;
pub mod render;
mod render_card;
mod render_controls;
mod render_picker;
pub mod requests;
pub mod resources;
pub mod screen;
#[cfg(test)]
pub mod shot_util;
pub mod snapshot;
pub mod spec;
pub mod text_edit;
pub mod window;
pub mod window_proc;
pub mod window_state;

pub use screen::{AppRequest, Effect, Event, FileFilter, ImportSource, Screen};
pub use spec::{Card, Control, Glyph, Id, ImageKey, Leading, Node};

#[cfg(test)]
mod forms_tests;
