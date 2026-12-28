//! Type to search and keyboard selection (Q42): matching, key handling and the filtered layout.
//! Pure; the window side is `window_keys`.

use super::layout::{layout, CellLayout, PopupLayout};
use super::spec::PopupSpec;
use crate::config::{PopupMetrics, PopupView};
use crate::ui_common::RectF;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dir {
    Left,
    Right,
    Up,
    Down,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Char(char),
    Backspace,
    Escape,
    Enter,
    Arrow(Dir),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Nothing,
    Redraw,
    /// The query changed: filter and lay out again.
    Relayout,
    Activate(usize),
    Close,
}

/// The typed text and the keyboard selection (an item index).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Search {
    pub query: String,
    pub selected: Option<usize>,
}

/// Lower case with every Turkish i (`i ı İ I`) folded to `i`, so either keyboard finds either spelling.
fn fold(text: &str) -> String {
    text.chars()
        // The combining dot of a decomposed capital İ
        .filter(|c| *c != '\u{307}')
        .flat_map(|c| match c {
            'I' | 'İ' | 'ı' => 'i'.to_lowercase(),
            other => other.to_lowercase(),
        })
        .collect()
}

pub fn matches(title: &str, query: &str) -> bool {
    fold(title).contains(&fold(query))
}

fn shown(cell: &CellLayout) -> bool {
    cell.button.width() > 0.0
}

/// Shown cells in reading order (top to bottom, then left to right).
fn reading_order(cells: &[CellLayout]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..cells.len()).filter(|i| shown(&cells[*i])).collect();
    order.sort_by(|a, b| {
        let (a, b) = (cells[*a].button, cells[*b].button);
        a.top.total_cmp(&b.top).then(a.left.total_cmp(&b.left))
    });
    order
}

/// Left/right walk the reading order; up/down take the nearest row, then the nearest column.
fn step(cells: &[CellLayout], current: Option<usize>, dir: Dir) -> Option<usize> {
    let order = reading_order(cells);
    let Some(at) = current.and_then(|c| order.iter().position(|i| *i == c)) else { return order.first().copied() };
    let here = cells[order[at]].button;
    let found = match dir {
        Dir::Left => at.checked_sub(1).map(|i| order[i]),
        Dir::Right => order.get(at + 1).copied(),
        Dir::Up | Dir::Down => {
            let sign = if dir == Dir::Down { 1.0 } else { -1.0 };
            let distance = |i: usize| {
                let c = cells[i].button;
                (sign * (c.top - here.top), (c.center_x() - here.center_x()).abs())
            };
            let beyond = order.iter().copied().filter(|i| distance(*i).0 > 0.5);
            beyond.min_by(|a, b| distance(*a).0.total_cmp(&distance(*b).0).then(distance(*a).1.total_cmp(&distance(*b).1)))
        }
    };
    found.or(Some(order[at]))
}

impl Search {
    pub fn select_first(&mut self, cells: &[CellLayout]) {
        self.selected = reading_order(cells).first().copied();
    }

    pub fn press(&mut self, key: Key, cells: &[CellLayout]) -> Outcome {
        match key {
            Key::Char(c) if c.is_control() || (self.query.is_empty() && c.is_whitespace()) => Outcome::Nothing,
            Key::Char(c) => {
                self.query.push(c);
                Outcome::Relayout
            }
            Key::Backspace => match self.query.pop() {
                Some(_) => self.after_edit(),
                None => Outcome::Nothing,
            },
            Key::Escape if self.query.is_empty() => Outcome::Close,
            Key::Escape => {
                self.query.clear();
                self.after_edit()
            }
            Key::Enter => self.selected.filter(|i| cells.get(*i).is_some_and(shown)).map_or(Outcome::Nothing, Outcome::Activate),
            Key::Arrow(dir) => {
                self.selected = step(cells, self.selected, dir);
                Outcome::Redraw
            }
        }
    }

    fn after_edit(&mut self) -> Outcome {
        if self.query.is_empty() {
            self.selected = None;
        }
        Outcome::Relayout
    }
}

/// Top-left of the grid: the first band, else the first shown cell.
fn origin(l: &PopupLayout) -> Option<(f32, f32)> {
    let band = l.sections.as_ref().and_then(|s| s.bands.first()).map(|b| b.rect);
    band.or_else(|| l.cells.iter().find(|c| shown(c)).map(|c| c.button)).map(|r| (r.left, r.top))
}

fn moved(cell: CellLayout, dx: f32, dy: f32) -> CellLayout {
    CellLayout { button: cell.button.offset(dx, dy), icon: cell.icon.offset(dx, dy), label: cell.label.map(|l| l.offset(dx, dy)) }
}

/// The spec of only the `visible` items, and the full plan's index of each band that survives.
fn narrowed(spec: &PopupSpec, visible: &[bool]) -> (PopupSpec, Vec<usize>) {
    let mut sub = PopupSpec { items: visible.iter().filter(|v| **v).count(), ..spec.clone() };
    let mut kept = Vec::new();
    if let Some(plan) = sub.sections.as_mut() {
        let band_of: Vec<usize> = plan.band_of.iter().zip(visible).filter(|(_, v)| **v).map(|(b, _)| *b).collect();
        kept = (0..plan.labels.len()).filter(|b| band_of.contains(b)).collect();
        plan.labels = kept.iter().map(|b| plan.labels[*b].clone()).collect();
        plan.colors = kept.iter().map(|b| plan.colors[*b]).collect();
        plan.band_of = band_of.iter().map(|b| kept.iter().position(|k| k == b).unwrap_or(0)).collect();
    }
    (sub, kept)
}

/// Layout showing only the `visible` items, packed from the top-left of the full grid. `cells`
/// stays indexed by item (hidden ones are empty) and the window keeps `size` (DIPs).
pub fn filtered_layout(spec: &PopupSpec, m: &PopupMetrics, v: &PopupView, size: (f32, f32), visible: &[bool]) -> PopupLayout {
    let full = layout(spec, m, v, size.0, size.1);
    if visible.iter().all(|v| *v) {
        return full;
    }
    let (sub_spec, kept) = narrowed(spec, visible);
    let mut sub = layout(&sub_spec, m, v, size.0, size.1);
    let (dx, dy) = match (origin(&full), origin(&sub)) {
        (Some(a), Some(b)) => (a.0 - b.0, a.1 - b.1),
        _ => (0.0, 0.0),
    };
    if let Some(sections) = sub.sections.as_mut() {
        for (band, original) in sections.bands.iter_mut().zip(&kept) {
            (band.rect, band.tint) = (band.rect.offset(dx, dy), *original);
            band.label = band.label.take().map(|(r, t)| (r.offset(dx, dy), t));
        }
    }
    let mut found = sub.cells.iter().map(|c| moved(*c, dx, dy));
    let hidden = CellLayout { button: RectF::default(), icon: RectF::default(), label: None };
    sub.cells = visible.iter().map(|v| v.then(|| found.next()).flatten().unwrap_or(hidden)).collect();
    let top_gap = origin(&full).map_or(0.0, |o| o.1 - full.viewport.top);
    let bottom = sub.cells.iter().map(|c| c.button.bottom).fold(0.0, f32::max);
    sub.max_scroll = (bottom + top_gap - sub.viewport.bottom).clamp(0.0, full.max_scroll);
    sub
}
