//! Group import: shared plan/apply machinery plus the TaskbarGroups and AppGroup sources.
//! The `.agz` backup source lives in `crate::backup`.

mod apply;
mod assets;
pub mod appgroup;
pub mod appgroup_settings;
mod plan;
pub mod rewrite;
pub mod taskbargroups;

#[cfg(test)]
pub(crate) mod test_util;
#[cfg(test)]
mod appgroup_tests;
#[cfg(test)]
mod taskbargroups_tests;

pub use apply::apply;
pub use assets::read_asset;
pub use plan::{
    Asset, AssetSource, ImportContext, ImportOptions, ImportPlan, ImportReport, ImportedGroup, PlannedGroup,
};

use crate::AppError;

pub(crate) fn storage_err(what: &str, e: impl std::fmt::Display) -> AppError {
    AppError::Storage(format!("{what}: {e}"))
}
