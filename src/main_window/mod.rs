//! Main window: group list with search, reorder, drag-out, row menu, import/export and settings.

mod actions;
mod rows;
mod screen;

#[cfg(test)]
mod main_tests;

pub use screen::MainScreen;

use crate::forms::Id;

const ID_SEARCH: Id = 1;
const ID_RELOAD: Id = 2;
const ID_ADD: Id = 3;
pub(crate) const ID_MORE: Id = 4;
const ID_RELEASE: Id = 5;
const LIST_GROUPS: Id = 10;
/// Row controls: `ROW_BASE + index * ROW_STRIDE + {ROW_EDIT, ROW_MENU, ROW_CARD}`.
const ROW_BASE: Id = 1000;
const ROW_STRIDE: Id = 4;
const ROW_EDIT: Id = 0;
const ROW_MENU: Id = 1;
const ROW_CARD: Id = 2;

const TIMER_SEARCH: u32 = 1;
const TIMER_WATCH: u32 = 2;

const TAG_MORE: u32 = 1;
const TAG_ROW: u32 = 2;
const TAG_DELETE: u32 = 3;
const TAG_AGZ: u32 = 4;
const TAG_TBG: u32 = 5;
const TAG_EXPORT: u32 = 6;
const TAG_OFFER: u32 = 7;

/// Overflow menu rows, in order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MoreItem {
    ImportAgz,
    ImportTbg,
    ImportAppGroup,
    Export,
    ForceTaskbarUpdate,
    Settings,
}

/// (row, text key, icon, separator above).
const MORE_ITEMS: [(MoreItem, &str, &str, bool); 6] = [
    (MoreItem::ImportAgz, "main.import_agz", "import_agz", false),
    (MoreItem::ImportTbg, "main.import_tbg", "import_tbg", false),
    (MoreItem::ImportAppGroup, "main.import_appgroup", "import_appgroup", false),
    (MoreItem::Export, "main.export", "export", false),
    (MoreItem::ForceTaskbarUpdate, "main.force_taskbar_update", "sync", true),
    (MoreItem::Settings, "main.settings", "settings", true),
];

/// Row menu: Open File Location, Duplicate, Delete.
const ROW_ITEMS: [(&str, &str, bool); 3] = [
    ("main.open_location", "open_location", false),
    ("main.duplicate", "duplicate", false),
    ("main.delete", "delete", true),
];
const ROW_OPEN_LOCATION: usize = 0;
const ROW_DUPLICATE: usize = 1;
const ROW_DELETE: usize = 2;

fn row_id(index: usize, part: Id) -> Id {
    ROW_BASE + index as Id * ROW_STRIDE + part
}

/// `(row index, part)` of a row control id.
fn row_of(id: Id) -> Option<(usize, Id)> {
    id.checked_sub(ROW_BASE).map(|r| ((r / ROW_STRIDE) as usize, r % ROW_STRIDE))
}
