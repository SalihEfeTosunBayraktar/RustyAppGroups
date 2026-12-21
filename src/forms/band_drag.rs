//! Cross-band drag resolution for unified sectioned lists (pure, no Direct2D).

use super::frame::Frame;
use super::input::Drag;
use super::spec::Node;
use crate::ui_common::RectF;

/// Resolved target when dropping an item card onto a sectioned list.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BandDrop {
    pub band: usize,
    pub slot: usize,
    pub line_y: f32,
    pub indent: bool,
    /// Header node index to outline softly when dropping onto an empty/collapsed band header.
    pub highlight_header: Option<usize>,
}

/// Returns `true` when `drag` is moving a non-header item across bands.
pub fn is_band_item_drag(frame: &Frame, drag: &Drag) -> bool {
    matches!(
        frame.body.nodes.get(drag.node),
        Some(Node::Card(c)) if !c.band_header && c.band.is_some_and(|(l, _)| l == drag.list)
    )
}

fn collect_headers(frame: &Frame, list: u32) -> Vec<(usize, usize, RectF)> {
    frame
        .body
        .nodes
        .iter()
        .zip(&frame.body.boxes)
        .enumerate()
        .filter_map(|(i, (n, b))| match n {
            Node::Card(c) if c.band_header && c.band.is_some_and(|(l, _)| l == list) => {
                Some((i, c.band?.1, b.rect))
            }
            _ => None,
        })
        .collect()
}

fn collect_items(frame: &Frame, list: u32, band: usize, skip_node: usize) -> Vec<RectF> {
    frame
        .body
        .nodes
        .iter()
        .zip(&frame.body.boxes)
        .enumerate()
        .filter_map(|(i, (n, b))| match n {
            Node::Card(c) if i != skip_node && !c.band_header && c.band == Some((list, band)) => {
                Some(b.rect)
            }
            _ => None,
        })
        .collect()
}

/// Resolves the destination band, slot within that band, and visual insertion line.
pub fn band_drop(frame: &Frame, drag: &Drag, scroll: f32) -> Option<BandDrop> {
    if !is_band_item_drag(frame, drag) {
        return None;
    }
    let headers = collect_headers(frame, drag.list);
    if headers.is_empty() {
        return None;
    }
    let y = drag.cur.1 - frame.viewport.top + scroll;
    let active = headers.iter().rev().find(|(_, _, r)| r.top <= y).copied().unwrap_or(headers[0]);
    let (header_node, band, header_rect) = active;
    let on_header = y >= header_rect.top && y <= header_rect.bottom;
    let items = collect_items(frame, drag.list, band, drag.node);
    if items.is_empty() {
        return Some(BandDrop {
            band,
            slot: usize::MAX,
            line_y: header_rect.bottom + 1.0,
            indent: false,
            highlight_header: Some(header_node),
        });
    }
    let slot = items.iter().filter(|r| r.center_y() < y).count();
    let line_y = match items.get(slot) {
        Some(r) => r.top - 1.0,
        None => items.last().map_or(header_rect.bottom + 1.0, |r| r.bottom + 1.0),
    };
    Some(BandDrop {
        band,
        slot,
        line_y,
        indent: true,
        highlight_header: on_header.then_some(header_node),
    })
}
