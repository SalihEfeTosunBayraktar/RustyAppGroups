//! Vertical stacking of nodes and right-aligned control placement (pure, no Direct2D).

use super::spec::{Card, Control, Node};
use crate::config::FormsConfig;
use crate::ui_common::RectF;

/// Control rectangle plus its sub-parts (segments).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ControlBox {
    pub rect: RectF,
    pub parts: Vec<RectF>,
}

/// Placement of one node in its area's coordinates.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct NodeBox {
    pub rect: RectF,
    pub leading: Option<RectF>,
    /// Title / description column.
    pub text: RectF,
    pub controls: Vec<ControlBox>,
}

fn chars(text: &str) -> f32 {
    text.chars().count() as f32
}

/// Intrinsic width of a control; `None` for a wide text box that fills the row.
pub fn control_width(c: &Control, cfg: &FormsConfig) -> Option<f32> {
    let text_w = |s: &str| chars(s) * cfg.char_w;
    Some(match c {
        Control::Toggle { .. } => cfg.toggle_w,
        Control::Segmented { labels, .. } => labels.iter().map(|l| text_w(l) + cfg.segment_pad * 2.0).sum(),
        Control::Text { wide: true, .. } | Control::ColorPicker { .. } => return None,
        Control::Text { .. } => cfg.text_w,
        Control::Button { label, .. } => (text_w(label) + cfg.button_pad * 2.0).max(cfg.button_min_w),
        Control::IconButton { .. } | Control::ColorDot { .. } => cfg.icon_button,
        Control::Swatches { colors, .. } => {
            let n = colors.len() as f32;
            n * cfg.swatch_size + colors.len().saturating_sub(1) as f32 * cfg.swatch_gap
        }
        Control::Check { .. } => cfg.check_size,
        Control::Images { keys, more } => {
            let icons = keys.len() as f32 * (cfg.row_icon + cfg.row_icon_gap);
            icons + more.as_deref().map_or(0.0, text_w)
        }
        Control::Label(s) => text_w(s),
    })
}

fn control_parts(c: &Control, rect: RectF, cfg: &FormsConfig) -> Vec<RectF> {
    match c {
        Control::Segmented { labels, .. } => {
            let mut x = rect.left;
            labels
                .iter()
                .map(|l| {
                    let w = chars(l) * cfg.char_w + cfg.segment_pad * 2.0;
                    let part = RectF::new(x, rect.top, x + w, rect.bottom);
                    x += w;
                    part
                })
                .collect()
        }
        Control::Swatches { colors, .. } => {
            let mut x = rect.left;
            colors
                .iter()
                .map(|_| {
                    let part = RectF::new(x, rect.top, x + cfg.swatch_size, rect.bottom);
                    x += cfg.swatch_size + cfg.swatch_gap;
                    part
                })
                .collect()
        }
        Control::ColorPicker { .. } => {
            let bar_top = rect.bottom - cfg.picker_bar_h;
            vec![RectF::new(rect.left, rect.top, rect.right, bar_top - cfg.picker_gap), RectF::new(rect.left, bar_top, rect.right, rect.bottom)]
        }
        _ => Vec::new(),
    }
}

fn control_height(c: &Control, cfg: &FormsConfig) -> f32 {
    match c {
        Control::ColorPicker { .. } => cfg.picker_field_h + cfg.picker_gap + cfg.picker_bar_h,
        _ => cfg.control_h,
    }
}

/// Places `controls` right-aligned between `left` and `right`, vertically centred on `cy`.
/// Returns the boxes (in control order) and the left edge of the leftmost control.
pub fn place_controls(controls: &[Control], left: f32, right: f32, cy: f32, cfg: &FormsConfig) -> (Vec<ControlBox>, f32) {
    let widths: Vec<Option<f32>> = controls.iter().map(|c| control_width(c, cfg)).collect();
    let fixed: f32 = widths.iter().flatten().sum::<f32>() + cfg.control_gap * controls.len().saturating_sub(1) as f32;
    let fill = (right - left - fixed).max(0.0);
    let mut x = right;
    let mut boxes = vec![ControlBox::default(); controls.len()];
    for (i, c) in controls.iter().enumerate().rev() {
        let w = widths[i].unwrap_or(fill);
        let half = control_height(c, cfg) * 0.5;
        let rect = RectF::new(x - w, cy - half, x, cy + half);
        boxes[i] = ControlBox { parts: control_parts(c, rect, cfg), rect };
        x -= w + cfg.control_gap;
    }
    (boxes, x + cfg.control_gap)
}

fn card_box(card: &Card, mut rect: RectF, cfg: &FormsConfig) -> NodeBox {
    if card.indent {
        rect.left = (rect.left + cfg.indent_x).min(rect.right);
    }
    let inner = rect.inset(cfg.card_pad, 0.0);
    let leading = card.leading.as_ref().map(|_| RectF::from_xywh(inner.left, rect.center_y() - cfg.leading_size * 0.5, cfg.leading_size, cfg.leading_size));
    let text_left = leading.map_or(inner.left, |l| l.right + cfg.leading_gap);
    // A wide text box starts after a fixed label column, so titled fields line up.
    let wide = card.controls.iter().any(|c| matches!(c, Control::Text { wide: true, .. }));
    let fill_left = if wide && !card.title.is_empty() { text_left + cfg.label_col_w } else { text_left };
    let (controls, controls_left) = place_controls(&card.controls, fill_left, inner.right, rect.center_y(), cfg);
    let text_right = if card.controls.is_empty() { inner.right } else { controls_left - cfg.control_gap * 2.0 };
    NodeBox { rect, leading, text: RectF::new(text_left, rect.top, text_right.max(text_left), rect.bottom), controls }
}

/// Height of a node.
pub fn node_height(node: &Node, cfg: &FormsConfig) -> f32 {
    match node {
        Node::Title(_) => cfg.title_h,
        Node::Section(_) => cfg.section_h,
        Node::Card(c) => {
            let base = if c.desc.is_empty() { cfg.card_h_compact } else { cfg.card_h };
            let tallest = c.controls.iter().map(|c| control_height(c, cfg)).fold(cfg.control_h, f32::max);
            base + tallest - cfg.control_h
        }
        Node::Toolbar(_) => cfg.toolbar_h,
        Node::Note { .. } => cfg.note_h,
        Node::Empty { .. } => cfg.empty_h,
        Node::Link { .. } => cfg.link_h,
    }
}

/// Stacks `nodes` from `top` across `width`; returns the boxes and the total height used.
pub fn layout_nodes(nodes: &[Node], width: f32, top: f32, cfg: &FormsConfig) -> (Vec<NodeBox>, f32) {
    let (left, right) = (cfg.pad_x, (width - cfg.pad_x).max(cfg.pad_x));
    let mut y = top;
    let mut boxes = Vec::with_capacity(nodes.len());
    for node in nodes {
        let h = node_height(node, cfg);
        let rect = RectF::new(left, y, right, y + h);
        boxes.push(match node {
            Node::Card(card) => card_box(card, rect, cfg),
            Node::Toolbar(controls) => {
                let (controls, _) = place_controls(controls, left, right, rect.center_y(), cfg);
                NodeBox { rect, text: rect, controls, leading: None }
            }
            _ => NodeBox { rect, text: rect, ..NodeBox::default() },
        });
        let gap = if matches!(node, Node::Card(_)) { cfg.card_gap } else { 0.0 };
        y += h + gap;
    }
    (boxes, y - top)
}
