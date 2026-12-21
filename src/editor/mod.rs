//! Group editor: name, icon, items (add, drop, edit, reorder, remove), customize options, save.

mod actions;
mod customize;
mod item_page;
mod nodes;
mod save_flow;
mod screen;

#[cfg(test)]
mod editor_tests;

pub use screen::EditorScreen;

use crate::forms::Id;

const ID_NAME: Id = 1;
const ID_ICON_KIND: Id = 2;
const ID_ICON_BROWSE: Id = 3;
const ID_ADD: Id = 4;
const ID_SORT: Id = 5;
const ID_COLUMNS: Id = 6;
const ID_LAYOUT: Id = 7;
const ID_HEADER: Id = 8;
const ID_HEADER_POS: Id = 9;
const ID_LABELS: Id = 10;
const ID_LABEL_SIZE: Id = 11;
const ID_LABEL_POS: Id = 12;
const ID_TRAY: Id = 13;
const ID_SAVE: Id = 14;
const ID_CANCEL: Id = 15;
const ID_ITEM_TITLE: Id = 20;
const ID_ITEM_ARGS: Id = 21;
const ID_ITEM_ICON: Id = 22;
const ID_ITEM_RESET: Id = 23;
const ID_ITEM_DONE: Id = 24;
const LIST_ITEMS: Id = 30;
/// Item rows: `ITEM_BASE + index * ITEM_STRIDE + {ITEM_EDIT, ITEM_REMOVE}`.
const ITEM_BASE: Id = 1000;
const ITEM_STRIDE: Id = 4;
const ITEM_EDIT: Id = 0;
const ITEM_REMOVE: Id = 1;

const TAG_ADD: u32 = 1;
const TAG_ICON: u32 = 2;
const TAG_ITEM_ICON: u32 = 3;

fn item_id(index: usize, part: Id) -> Id {
    ITEM_BASE + index as Id * ITEM_STRIDE + part
}

fn item_of(id: Id) -> Option<(usize, Id)> {
    id.checked_sub(ITEM_BASE).map(|r| ((r / ITEM_STRIDE) as usize, r % ITEM_STRIDE))
}

/// Which page the editor shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Page {
    Main,
    Item(usize),
}
