//! Process model: CLI, fast helper path, resident instance and request routing.

pub mod cli;
pub mod helper;
pub mod hotkeys;
pub mod info;
pub mod ipc;
pub mod language;
pub mod message;
pub mod resident;
pub mod router;

mod resident_events;
mod resident_hotkeys;
mod resident_requests;
mod resident_update;
mod store_watch;
mod window;

pub use cli::Command;
pub use helper::{forward_or_claim, Outcome};
pub use message::{ClickPoint, Message};
pub use resident::run_resident;
pub use router::{EditorHost, MainHost, PopupHost, Router};
