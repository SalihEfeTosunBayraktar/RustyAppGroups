//! Import preview: pick groups from a .agz backup, TaskbarGroups or AppGroup, then import.

mod plan_load;
mod screen;

#[cfg(test)]
mod import_dialog_tests;

pub use screen::ImportScreen;

use crate::forms::Id;

const ID_ALL: Id = 1;
const ID_NONE: Id = 2;
const ID_IMPORT: Id = 3;
const ID_CANCEL: Id = 4;
/// Group rows: `ROW_BASE + index`.
const ROW_BASE: Id = 1000;
const TAG_MISSING: u32 = 1;
