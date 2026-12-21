//! Editor event handling.

use std::path::PathBuf;

use super::screen::EditorScreen;
use super::*;
use crate::forms::{Effect, Event, FileFilter};
use crate::group_ops::drop_items::{resolve_all, Dropped};
use crate::group_ops::IconChoice;
use crate::model::PathData;

impl EditorScreen {
    pub(super) fn on_event(&mut self, event: Event) -> Vec<Effect> {
        match (self.page, event) {
            (_, Event::Escape) => self.on_escape(),
            (Page::Main, Event::Text { id: ID_NAME, text }) => {
                self.group.group_name = text;
                Vec::new()
            }
            (Page::Main, Event::Text { id: ID_COLUMNS, text }) => {
                self.on_columns(text);
                Vec::new()
            }
            (Page::Item(i), Event::Text { id, text }) => {
                self.on_item_text(i, id, text);
                Vec::new()
            }
            (Page::Main, Event::Submit { .. }) => self.save(),
            (_, Event::Activate { id, option }) => self.on_activate(id, option),
            (Page::Main, Event::Reorder { list: LIST_ITEMS, from, to }) => {
                if from < self.group.path.len() && to < self.group.path.len() {
                    self.group.path.move_index(from, to);
                }
                Vec::new()
            }
            (Page::Main, Event::Dropped(items)) => self.add_items(&items),
            (_, Event::Files { tag, paths }) => self.on_files(tag, paths),
            _ => Vec::new(),
        }
    }

    fn on_escape(&mut self) -> Vec<Effect> {
        match self.page {
            Page::Item(_) => {
                self.page = Page::Main;
                vec![Effect::Retitle]
            }
            Page::Main => vec![Effect::Close],
        }
    }

    fn filter(&self, key: &str, patterns: &[String]) -> FileFilter {
        FileFilter { label: self.t(key), patterns: patterns.to_vec() }
    }

    fn open_files(&self, tag: u32, multi: bool) -> Effect {
        let e = &self.app.editor;
        let filter = if tag == TAG_ADD { self.filter("editor.item_filter", &e.item_patterns) } else { self.filter("editor.image_filter", &e.image_patterns) };
        Effect::OpenFiles { tag, filter, multi, folders: false }
    }

    fn on_activate(&mut self, id: Id, option: usize) -> Vec<Effect> {
        self.error = None;
        match id {
            ID_SAVE => self.save(),
            ID_CANCEL => vec![Effect::Close],
            ID_ADD => vec![self.open_files(TAG_ADD, true)],
            ID_ICON_BROWSE => vec![self.open_files(TAG_ICON, false)],
            ID_ICON_KIND => self.on_icon_kind(option),
            ID_ITEM_ICON => vec![self.open_files(TAG_ITEM_ICON, false)],
            ID_ITEM_RESET => self.set_item_icon(None),
            ID_ITEM_DONE => self.on_escape(),
            _ if self.on_customize(id, option) => Vec::new(),
            _ => self.on_item_row(id),
        }
    }

    fn on_icon_kind(&mut self, option: usize) -> Vec<Effect> {
        match option.checked_sub(1).and_then(|i| self.app.editor.grid_edges.get(i)) {
            Some(edge) => {
                self.icon = IconChoice::Grid(*edge);
                Vec::new()
            }
            None if matches!(self.icon, IconChoice::Image(_)) => Vec::new(),
            None => {
                self.icon = IconChoice::None;
                vec![self.open_files(TAG_ICON, false)]
            }
        }
    }

    fn on_item_row(&mut self, id: Id) -> Vec<Effect> {
        let Some((index, part)) = item_of(id) else { return Vec::new() };
        if index >= self.group.path.len() {
            return Vec::new();
        }
        match part {
            ITEM_EDIT => {
                self.page = Page::Item(index);
                vec![Effect::Retitle]
            }
            ITEM_REMOVE => {
                self.group.path.shift_remove_index(index);
                self.auto_columns();
                Vec::new()
            }
            _ => Vec::new(),
        }
    }

    fn on_files(&mut self, tag: u32, mut paths: Vec<PathBuf>) -> Vec<Effect> {
        match tag {
            TAG_ADD => self.add_items(&paths.into_iter().map(Dropped::File).collect::<Vec<_>>()),
            TAG_ICON if !paths.is_empty() => {
                self.icon = IconChoice::Image(paths.swap_remove(0));
                Vec::new()
            }
            TAG_ITEM_ICON if !paths.is_empty() => self.set_item_icon(Some(paths.swap_remove(0).to_string_lossy().into_owned())),
            _ => Vec::new(),
        }
    }

    fn set_item_icon(&mut self, icon: Option<String>) -> Vec<Effect> {
        if let Page::Item(i) = self.page {
            if let Some(data) = self.item_mut(i) {
                data.icon = icon;
            }
        }
        Vec::new()
    }

    /// Adds files, Start menu / AppsFolder items and group shortcuts (as subgroups), skipping duplicates.
    pub(super) fn add_items(&mut self, items: &[Dropped]) -> Vec<Effect> {
        let paths = &self.ctx.paths;
        for path in resolve_all(items, &paths.groups_dir(), &paths.start_shortcuts_dir()) {
            if !self.group.path.keys().any(|k| k.eq_ignore_ascii_case(&path)) {
                self.group.path.insert(path, PathData::default());
            }
        }
        self.auto_columns();
        Vec::new()
    }
}
