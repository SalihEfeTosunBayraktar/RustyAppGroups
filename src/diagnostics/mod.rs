//! The bug report file the user creates on request; nothing is ever sent by the app.

mod event_log;
mod report;
mod scrub;
mod system;

#[cfg(test)]
mod report_tests;

pub use event_log::{item_kind, note};
pub use report::create_report;
pub use system::downloads_dir;
