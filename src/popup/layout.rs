//! Rectangles (DIPs, window coordinates, unscrolled) for header, card and cells.

use super::metrics::{button_size, cell_size, grid_height, grid_width};
use super::sections::SectionBands;
use super::spec::{HeaderPos, LabelMode, PopupSpec};
use crate::config::{PopupMetrics, PopupView};
use crate::ui_common::RectF;

#[derive(Debug, Clone, PartialEq)]
pub struct HeaderLayout {
    pub band: RectF,
    pub text: RectF,
    pub edit: RectF,
    pub glyph: RectF,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CellLayout {
    pub button: RectF,
    pub icon: RectF,
    pub label: Option<RectF>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PopupLayout {
    pub width: f32,
    pub height: f32,
    pub header: Option<HeaderLayout>,
    /// Card background area and the y of its 1 px separator line.
    pub card: Option<(RectF, f32)>,
    /// Clip/scroll viewport of the grid.
    pub viewport: RectF,
    pub cells: Vec<CellLayout>,
    pub max_scroll: f32,
    /// Tinted section bands under the cells, if the group has sections.
    pub sections: Option<SectionBands>,
}

/// Lays out a popup of `height` DIPs (already capped) for `spec`.
pub fn layout(spec: &PopupSpec, m: &PopupMetrics, v: &PopupView, width: f32, height: f32) -> PopupLayout {
    let header_h = m.header_height as f32;
    let (header, viewport) = match spec.header {
        None => (None, RectF::new(0.0, 0.0, width, height)),
        Some(HeaderPos::Top) => (Some(header(spec, v, RectF::new(0.0, 0.0, width, header_h))), RectF::new(0.0, header_h, width, height)),
        Some(HeaderPos::Bottom) => {
            let band = RectF::new(0.0, height - header_h, width, height);
            (Some(header(spec, v, band)), RectF::new(0.0, 0.0, width, height - header_h))
        }
    };
    let card = spec.card.then(|| {
        let line = if spec.header == Some(HeaderPos::Bottom) { viewport.bottom } else { viewport.bottom - v.card_border };
        (viewport, line)
    });
    let (grid_w, grid_h) = (grid_width(spec, m), grid_height(spec, m));
    let origin_x = (width - grid_w) * 0.5;
    let origin_y = viewport.top + ((viewport.height() - grid_h) * 0.5).max(v.padding_top_no_header as f32 * 0.5);
    let (cells, sections) = match &spec.sections {
        Some(plan) => {
            let (cells, bands) = plan.place(spec, m, v, (origin_x, origin_y));
            (cells, Some(bands))
        }
        None => ((0..spec.items as u32).map(|i| cell(spec, m, v, (i % spec.columns, i / spec.columns), (origin_x, origin_y))).collect(), None),
    };
    let content_bottom = origin_y + grid_h + (origin_y - viewport.top);
    PopupLayout { width, height, header, card, viewport, cells, max_scroll: (content_bottom - viewport.bottom).max(0.0), sections }
}

fn header(spec: &PopupSpec, v: &PopupView, band: RectF) -> HeaderLayout {
    let (left, pad) = if spec.card { (v.header_margin_left_card, v.edit_padding_card) } else { (v.header_margin_left, v.edit_padding) };
    let side = (v.edit_glyph_size + pad * 2) as f32;
    let right = band.right - v.header_margin_right as f32;
    let edit = RectF::from_xywh(right - side, band.center_y() - side * 0.5, side, side);
    let glyph = edit.centered(v.edit_glyph_size as f32, v.edit_glyph_size as f32);
    let text = RectF::new(band.left + left as f32, band.top, edit.left, band.bottom);
    HeaderLayout { band, text, edit, glyph }
}

/// Cell at grid position `(col, row)` from `origin`.
pub(super) fn cell(spec: &PopupSpec, m: &PopupMetrics, v: &PopupView, (col, row): (u32, u32), origin: (f32, f32)) -> CellLayout {
    let (cw, ch) = cell_size(spec.labels, m);
    let (col, row) = (col as f32, row as f32);
    let margin = m.cell_margin as f32;
    let (bw, bh) = button_size(spec.labels, m);
    let button = RectF::from_xywh(origin.0 + col * cw + margin, origin.1 + row * ch + margin, bw, bh);
    let icon = m.icon_size as f32;
    match spec.labels {
        LabelMode::None => CellLayout { button, icon: button.centered(icon, icon), label: None },
        LabelMode::Bottom => bottom_label(button, icon, v),
        LabelMode::Right => right_label(button, icon, v),
    }
}

fn bottom_label(button: RectF, icon: f32, v: &PopupView) -> CellLayout {
    let top = button.top + v.label_icon_top as f32;
    let icon_rect = RectF::from_xywh(button.center_x() - icon * 0.5, top, icon, icon);
    let max_w = button.width() - v.label_max_width_inset as f32;
    let label_top = icon_rect.bottom + v.label_icon_bottom as f32;
    let label = RectF::new(button.center_x() - max_w * 0.5, label_top, button.center_x() + max_w * 0.5, button.bottom);
    CellLayout { button, icon: icon_rect, label: Some(label) }
}

fn right_label(button: RectF, icon: f32, v: &PopupView) -> CellLayout {
    let gap = v.right_label_icon_margin as f32;
    let icon_rect = RectF::from_xywh(button.left + gap, button.center_y() - icon * 0.5, icon, icon);
    let left = icon_rect.right + gap;
    let max_w = button.width() - icon - v.right_label_text_reserve as f32;
    let label = RectF::new(left, button.top, (left + max_w).min(button.right - v.label_max_width_inset as f32), button.bottom);
    CellLayout { button, icon: icon_rect, label: Some(label) }
}

impl PopupLayout {
    /// Index of the cell under (x, y) in window DIPs with the grid scrolled by `scroll`.
    pub fn cell_at(&self, x: f32, y: f32, scroll: f32) -> Option<usize> {
        if !self.viewport.contains(x, y) {
            return None;
        }
        self.cells.iter().position(|c| c.button.contains(x, y + scroll))
    }

    pub fn on_edit(&self, x: f32, y: f32) -> bool {
        self.header.as_ref().is_some_and(|h| h.edit.contains(x, y))
    }
}
