//! Preview geometry: fitting, side-by-side boxes, tooltip size and placement around the popup.

use super::layout::{fit, place, thumbs, tooltip};
use crate::config::{embedded_app, PreviewConfig};
use crate::popup::placement::IRect;

fn cfg() -> PreviewConfig {
    embedded_app().popup_view.preview.clone()
}

fn r(left: i32, top: i32, right: i32, bottom: i32) -> IRect {
    IRect { left, top, right, bottom }
}

#[test]
fn fit_keeps_aspect_and_never_upscales() {
    let c = cfg();
    let (w, h) = fit(1920.0, 1080.0, &c);
    assert!(w <= c.thumb_max_width + 0.01 && h <= c.thumb_max_height + 0.01);
    assert!((w / h - 1920.0 / 1080.0).abs() < 0.01);
    assert_eq!(fit(50.0, 40.0, &c), (50.0, 40.0));
    assert_eq!(fit(0.0, 0.0, &c), (c.thumb_max_width, c.thumb_max_height));
}

#[test]
fn boxes_sit_side_by_side_inside_the_window() {
    let c = cfg();
    let l = thumbs(&[(1920.0, 1080.0), (800.0, 1200.0), (300.0, 200.0)], &c);
    assert_eq!(l.boxes.len(), 3);
    for pair in l.boxes.windows(2) {
        assert!((pair[1].frame.left - pair[0].frame.right - c.gap).abs() < 0.01);
        assert_eq!(pair[0].frame.top, pair[1].frame.top);
    }
    for b in &l.boxes {
        assert!(b.frame.left >= 0.0 && b.frame.right <= l.width && b.frame.bottom <= l.height);
        assert!(b.thumb.left >= b.frame.left && b.thumb.right <= b.frame.right && b.thumb.bottom <= b.title.top);
        assert!(b.title.bottom <= b.frame.bottom);
    }
}

#[test]
fn wide_windows_still_get_the_minimum_area_height() {
    let c = cfg();
    let l = thumbs(&[(4000.0, 200.0)], &c);
    assert!(l.boxes[0].title.top - l.boxes[0].frame.top >= c.thumb_min_height);
}

#[test]
fn tooltip_width_is_clamped() {
    let c = cfg();
    assert_eq!(tooltip((10.0, 16.0), (10.0, 14.0), &c).0, c.tooltip_min_width);
    assert_eq!(tooltip((5000.0, 16.0), (10.0, 14.0), &c).0, c.tooltip_max_width);
}

#[test]
fn place_prefers_above_then_below_then_beside() {
    let work = r(0, 0, 1920, 1040);
    let cell = r(900, 900, 940, 940);
    // Popup at the bottom: preview goes above it, centred on the cell
    let (x, y) = place((300, 150), cell, r(800, 850, 1100, 1040), work, 8);
    assert_eq!((x, y), (920 - 150, 850 - 8 - 150));
    // Popup at the top: below it
    let (_, y) = place((300, 150), r(900, 10, 940, 50), r(800, 0, 1100, 200), work, 8);
    assert_eq!(y, 208);
    // Tall popup filling the work area: beside it on the right
    let (x, _) = place((300, 150), cell, r(800, 0, 1100, 1040), work, 8);
    assert_eq!(x, 1108);
    // ... or on the left when the right side has no room
    let (x, _) = place((300, 150), r(1800, 500, 1840, 540), r(1700, 0, 1920, 1040), work, 8);
    assert_eq!(x, 1700 - 8 - 300);
}

#[test]
fn place_stays_inside_the_work_area() {
    let work = r(0, 0, 1920, 1040);
    let (x, _) = place((400, 100), r(0, 900, 40, 940), r(0, 850, 300, 1040), work, 8);
    assert_eq!(x, 0);
    let (x, _) = place((400, 100), r(1880, 900, 1920, 940), r(1600, 850, 1920, 1040), work, 8);
    assert_eq!(x, 1520);
}
