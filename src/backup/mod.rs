//! `.agz` backups: a zip of `appgroups.json` and `Groups/**`.

mod agz;
mod export;

#[cfg(test)]
mod backup_tests;

pub use agz::preview_agz;
pub use export::{export_backup, ExportSummary};
