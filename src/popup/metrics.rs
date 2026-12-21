//! Popup size in DIPs and pixels (`PopupWindow.xaml.cs` InitializeWindow).

use super::spec::{LabelMode, PopupSpec};
use crate::config::PopupMetrics;

/// Button (cell without margin) size in DIPs for a label mode.
pub fn button_size(labels: LabelMode, m: &PopupMetrics) -> (f32, f32) {
    let (w, h) = match labels {
        LabelMode::None => (m.button_size, m.button_size),
        LabelMode::Bottom => (m.button_size_label_bottom, m.button_size_label_bottom),
        LabelMode::Right => (m.right_label_width, m.right_label_height),
    };
    (w as f32, h as f32)
}

/// Cell (button plus margin on both sides) size in DIPs.
pub fn cell_size(labels: LabelMode, m: &PopupMetrics) -> (f32, f32) {
    let (w, h) = button_size(labels, m);
    let margin = (m.cell_margin * 2) as f32;
    (w + margin, h + margin)
}

/// Grid width in DIPs: `columns` cells, at least two with a header (unless right labels),
/// at least `min_width_right_labels` with right labels.
pub fn grid_width(spec: &PopupSpec, m: &PopupMetrics) -> f32 {
    match &spec.sections {
        Some(plan) => plan.grid_size(spec, m).0,
        None => plain_grid_width(spec, m),
    }
}

/// Grid width without section bands.
pub fn plain_grid_width(spec: &PopupSpec, m: &PopupMetrics) -> f32 {
    let (cell_w, _) = cell_size(spec.labels, m);
    let right = spec.labels == LabelMode::Right;
    let mut cols = spec.columns;
    if spec.header.is_some() && cols < m.min_cols_with_header && !right {
        cols = m.min_cols_with_header;
    }
    let width = cols as f32 * cell_w;
    if right { width.max(m.min_width_right_labels as f32) } else { width }
}

pub fn grid_height(spec: &PopupSpec, m: &PopupMetrics) -> f32 {
    if let Some(plan) = &spec.sections {
        return plan.grid_size(spec, m).1;
    }
    spec.rows() as f32 * cell_size(spec.labels, m).1
}

/// Uncapped window size in DIPs: grid + padding, + header, + card extra.
pub fn window_size_dip(spec: &PopupSpec, m: &PopupMetrics) -> (f32, f32) {
    let width = grid_width(spec, m) + m.padding_x as f32;
    let mut height = grid_height(spec, m) + m.padding_y as f32;
    if spec.header.is_some() {
        height += m.header_height as f32;
    }
    if spec.card {
        height += m.card_header_extra as f32;
    }
    (width, height)
}

/// Window size in pixels at `scale`, height capped at `work_height_px - height_cap_margin`.
pub fn window_size_px(spec: &PopupSpec, m: &PopupMetrics, scale: f32, work_height_px: i32) -> (i32, i32) {
    let (w, h) = window_size_dip(spec, m);
    let cap = work_height_px - m.height_cap_margin as i32;
    let h_px = ((h * scale).round() as i32).min(cap.max(1));
    ((w * scale).round() as i32, h_px)
}
