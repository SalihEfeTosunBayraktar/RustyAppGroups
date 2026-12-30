//! The contract between a form window and its content. Screens are plain Rust (no Win32), so their
//! behaviour is unit-tested by feeding events and checking nodes and effects.

use std::path::PathBuf;

use super::spec::{Id, Node};
use crate::group_ops::drop_items::Dropped;
use crate::menu;
use crate::model::Shortcut;

/// Input a screen reacts to.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// The window was just created.
    Opened,
    /// Button, icon button, toggle, check, link or card click; `option` is the segment index.
    Activate { id: Id, option: usize },
    Text { id: Id, text: String },
    /// Pressed or dragged inside `part` of a color picker; `x`, `y` are 0..=1 from its top left.
    Pick { id: Id, part: usize, x: f32, y: f32 },
    /// Enter inside a text box.
    Submit { id: Id },
    Reorder { list: Id, from: usize, to: usize },
    /// Dragged an item card into `band` at `slot` within that band (`usize::MAX` = end).
    MoveToBand { list: Id, from: usize, band: usize, slot: usize },
    /// The leading image of a `drag_out` card started a drag.
    DragOut { list: Id, index: usize },
    Menu { tag: u32, pick: usize },
    Files { tag: u32, paths: Vec<PathBuf> },
    SaveTo { tag: u32, path: PathBuf },
    Confirm { tag: u32, yes: bool },
    Timer(u32),
    Dropped(Vec<Dropped>),
    /// A key with its modifiers, only while `Screen::records_keys`.
    Keys(Shortcut),
    /// Groups changed elsewhere (file watcher, another window).
    DataChanged,
    Escape,
}

/// File dialog filter: label and `*.ext` patterns.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileFilter {
    pub label: String,
    pub patterns: Vec<String>,
}

/// Requests handled by the resident app (other windows, data reload).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppRequest {
    DataChanged,
    OpenEditor(Option<String>),
    OpenSettings,
    OpenImport(ImportSource),
    SettingsChanged,
    /// A form window was destroyed (lets the resident drop caches and trim memory).
    WindowClosed,
    /// Release (or restore) the global shortcut keys while one is being recorded.
    PauseHotkeys(bool),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImportSource {
    Agz(PathBuf),
    TaskbarGroups(PathBuf),
    AppGroup(PathBuf),
}

/// What a screen asks its window to do.
#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    /// The app's menu below the control `anchor`; the pick (counting items only) returns as `Event::Menu`.
    Menu { tag: u32, anchor: Id, items: Vec<menu::Entry> },
    OpenFiles { tag: u32, filter: FileFilter, multi: bool, folders: bool },
    SaveFile { tag: u32, filter: FileFilter, name: String },
    Confirm { tag: u32, title: String, body: String },
    Message { title: String, body: String },
    DragOut(PathBuf),
    Timer { id: u32, ms: u32 },
    OpenPath(String),
    /// Opens the folder of a file with the file selected.
    ShowInFolder(PathBuf),
    Request(AppRequest),
    /// Clears cached bitmaps so overwritten icons are reloaded from disk.
    ReloadImages,
    /// Re-read the title (rename).
    Retitle,
    Close,
}

pub trait Screen {
    fn title(&self) -> String;
    fn header(&self) -> Vec<Node> {
        Vec::new()
    }
    fn body(&self) -> Vec<Node>;
    fn footer(&self) -> Vec<Node> {
        Vec::new()
    }
    fn handle(&mut self, event: Event) -> Vec<Effect>;
    /// The next key press is a shortcut to record: the window sends it as `Event::Keys`.
    fn records_keys(&self) -> bool {
        false
    }
    /// Registers the window as an OLE drop target.
    fn accepts_drop(&self) -> bool {
        false
    }
}
