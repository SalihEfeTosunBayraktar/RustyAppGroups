//! Preview geometry: thumbnail boxes, the name/path tooltip, and where the window goes on screen.

use crate::config::PreviewConfig;
use crate::popup::placement::IRect;
use crate::ui_common::RectF;

/// One window's box in DIPs: hover fill, DWM thumbnail destination, title line.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThumbBox {
    pub frame: RectF,
    pub thumb: RectF,
    pub title: RectF,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ThumbLayout {
    pub width: f32,
    pub height: f32,
    pub boxes: Vec<ThumbBox>,
}

/// Size of a `w` x `h` source fitted into the thumbnail area (never upscaled; unknown sizes fill it).
pub fn fit(w: f32, h: f32, c: &PreviewConfig) -> (f32, f32) {
    if w < 1.0 || h < 1.0 {
        return (c.thumb_max_width, c.thumb_max_height);
    }
    let s = (c.thumb_max_width / w).min(c.thumb_max_height / h).min(1.0);
    (w * s, h * s)
}

/// Boxes side by side for windows of the given source sizes (pixels of the source window).
pub fn thumbs(sources: &[(f32, f32)], c: &PreviewConfig) -> ThumbLayout {
    let fitted: Vec<(f32, f32)> = sources.iter().map(|(w, h)| fit(*w, *h, c)).collect();
    let area_h = fitted.iter().map(|f| f.1).fold(c.thumb_min_height, f32::max).min(c.thumb_max_height);
    let box_w = c.thumb_max_width + 2.0 * c.box_padding;
    let box_h = 2.0 * c.box_padding + area_h + c.title_gap + c.title_height;
    let boxes = fitted
        .iter()
        .enumerate()
        .map(|(i, (w, h))| {
            let frame = RectF::from_xywh(c.padding + i as f32 * (box_w + c.gap), c.padding, box_w, box_h);
            let area = RectF::from_xywh(frame.left + c.box_padding, frame.top + c.box_padding, c.thumb_max_width, area_h);
            let title_top = area.bottom + c.title_gap;
            let title = RectF::new(area.left, title_top, area.right, title_top + c.title_height);
            ThumbBox { frame, thumb: area.centered(*w, h.min(area_h)), title }
        })
        .collect::<Vec<_>>();
    let n = boxes.len() as f32;
    let width = 2.0 * c.padding + n * box_w + (n - 1.0).max(0.0) * c.gap;
    ThumbLayout { width, height: 2.0 * c.padding + box_h, boxes }
}

/// Tooltip size (DIPs) for measured name and path widths and line heights.
pub fn tooltip(name: (f32, f32), path: (f32, f32), c: &PreviewConfig) -> (f32, f32) {
    let text_w = name.0.max(path.0);
    let width = (text_w + 2.0 * c.padding).clamp(c.tooltip_min_width, c.tooltip_max_width);
    let height = 2.0 * c.padding + name.1 + c.tooltip_line_gap + path.1;
    (width.ceil(), height.ceil())
}

/// Top-left (px) of a `size` window: centred on the hovered cell, above the popup, else below,
/// else beside it; always kept inside the work area.
pub fn place(size: (i32, i32), cell: IRect, popup: IRect, work: IRect, offset: i32) -> (i32, i32) {
    let (w, h) = size;
    let clamp = |v: i32, lo: i32, hi: i32| v.min(hi).max(lo);
    let center_x = (cell.left + cell.right) / 2 - w / 2;
    let x = clamp(center_x, work.left, work.right - w);
    if popup.top - offset - h >= work.top {
        return (x, popup.top - offset - h);
    }
    if popup.bottom + offset + h <= work.bottom {
        return (x, popup.bottom + offset);
    }
    let y = clamp((cell.top + cell.bottom) / 2 - h / 2, work.top, work.bottom - h);
    if popup.right + offset + w <= work.right {
        return (popup.right + offset, y);
    }
    (clamp(popup.left - offset - w, work.left, work.right - w), y)
}
