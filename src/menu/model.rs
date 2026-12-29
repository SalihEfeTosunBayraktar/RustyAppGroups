//! Pure menu logic in DIPs: rows, hit testing, keyboard and pointer behaviour.

use crate::config::MenuView;
use crate::ui_common::RectF;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub label: String,
    /// Key in `[menu_view.icons]`.
    pub icon: &'static str,
}

/// One row; `None` is a separator.
pub type Entry = Option<Item>;

pub fn item(label: impl Into<String>, icon: &'static str) -> Entry {
    Some(Item { label: label.into(), icon })
}

/// Row rectangles inside the panel.
#[derive(Debug, Clone, PartialEq)]
pub struct Layout {
    pub width: f32,
    pub height: f32,
    pub rows: Vec<RectF>,
}

impl Layout {
    /// `text_width` is the widest label.
    pub fn new(entries: &[Entry], text_width: f32, m: &MenuView) -> Self {
        let chrome = 2.0 * m.pad + 2.0 * m.row_pad + m.icon_size + m.icon_gap;
        let width = (text_width + chrome).ceil().max(m.min_width);
        let mut top = m.pad;
        let rows = entries
            .iter()
            .map(|e| {
                let height = if e.is_some() { m.row_height } else { m.separator_height };
                let row = RectF::new(m.pad, top, width - m.pad, top + height);
                top += height;
                row
            })
            .collect();
        Self { width, height: top + m.pad, rows }
    }

    pub fn inside(&self, x: f32, y: f32) -> bool {
        RectF::new(0.0, 0.0, self.width, self.height).contains(x, y)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Up,
    Down,
    Home,
    End,
    Enter,
    Escape,
    Char(char),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Nothing,
    Redraw,
    Pick(usize),
    Close,
    /// Right button pressed outside the panel (closes too).
    RightOutside,
}

/// Selection state; hover and keyboard share `selected` (a row index).
pub struct Machine {
    pub layout: Layout,
    /// First letter of each item, lowercased; `None` for separators.
    initials: Vec<Option<char>>,
    pub selected: Option<usize>,
    pointer: (f32, f32),
}

fn lower(c: char) -> char {
    c.to_lowercase().next().unwrap_or(c)
}

impl Machine {
    /// `pointer` is where the mouse rests at opening, so that alone does not select a row.
    pub fn new(entries: &[Entry], layout: Layout, pointer: (f32, f32)) -> Self {
        let initials = entries.iter().map(|e| e.as_ref().map(|i| i.label.chars().next().map_or(' ', lower))).collect();
        Self { layout, initials, selected: None, pointer }
    }

    fn items(&self) -> impl DoubleEndedIterator<Item = usize> + '_ {
        self.initials.iter().enumerate().filter_map(|(i, c)| c.map(|_| i))
    }

    fn item_at(&self, x: f32, y: f32) -> Option<usize> {
        self.items().find(|&i| self.layout.rows[i].contains(x, y))
    }

    fn select(&mut self, row: Option<usize>) -> Step {
        if row == self.selected {
            return Step::Nothing;
        }
        self.selected = row;
        Step::Redraw
    }

    pub fn select_first(&mut self) {
        let first = self.items().next();
        self.selected = first;
    }

    pub fn key(&mut self, key: Key) -> Step {
        let at = self.selected;
        match key {
            Key::Down => {
                let next = self.items().find(|&i| at.is_none_or(|s| i > s)).or_else(|| self.items().next());
                self.select(next)
            }
            Key::Up => {
                let previous = self.items().rev().find(|&i| at.is_none_or(|s| i < s)).or_else(|| self.items().next_back());
                self.select(previous)
            }
            Key::Home => {
                let first = self.items().next();
                self.select(first)
            }
            Key::End => {
                let last = self.items().next_back();
                self.select(last)
            }
            Key::Enter => at.map_or(Step::Nothing, Step::Pick),
            Key::Escape => Step::Close,
            Key::Char(c) => self.letter(lower(c)),
        }
    }

    /// As Windows: the only item with that first letter runs, several are cycled through.
    fn letter(&mut self, c: char) -> Step {
        let found: Vec<usize> = self.items().filter(|&i| self.initials[i] == Some(c)).collect();
        match found.as_slice() {
            [] => Step::Nothing,
            [only] => Step::Pick(*only),
            many => {
                let next = many.iter().copied().find(|&i| self.selected.is_none_or(|s| i > s)).unwrap_or(many[0]);
                self.select(Some(next))
            }
        }
    }

    pub fn pointer_move(&mut self, x: f32, y: f32) -> Step {
        if (x, y) == self.pointer {
            return Step::Nothing;
        }
        self.pointer = (x, y);
        let row = self.item_at(x, y);
        self.select(row)
    }

    pub fn pointer_down(&mut self, x: f32, y: f32, right: bool) -> Step {
        match (self.layout.inside(x, y), right) {
            (true, _) => self.pointer_move(x, y),
            (false, false) => Step::Close,
            (false, true) => Step::RightOutside,
        }
    }

    /// Releasing over an item runs it, wherever the button went down (press, drag, release).
    pub fn pointer_up(&mut self, x: f32, y: f32) -> Step {
        self.item_at(x, y).map_or(Step::Nothing, Step::Pick)
    }
}
