use super::layout::layout;
use super::metrics::*;
use super::spec::{HeaderPos, LabelMode, PopupSpec};
use crate::config::embedded_app;
use crate::model::{Group, PathData};

fn spec(items: usize, columns: u32, header: Option<HeaderPos>, card: bool, labels: LabelMode) -> PopupSpec {
    PopupSpec { title: "G".into(), items, columns, header, card, labels, label_size: 12.0, sections: None }
}

#[test]
fn default_three_columns_matches_appgroup() {
    let m = &embedded_app().popup;
    // 3 * (40 + 8) + 30 = 174 ; 2 rows * 48 + 20 = 116
    assert_eq!(window_size_dip(&spec(5, 3, None, false, LabelMode::None), m), (174.0, 116.0));
}

#[test]
fn bottom_and_right_labels_change_cells() {
    let m = &embedded_app().popup;
    assert_eq!(window_size_dip(&spec(3, 3, None, false, LabelMode::Bottom), m), (3.0 * 64.0 + 30.0, 64.0 + 20.0));
    assert_eq!(window_size_dip(&spec(2, 1, None, false, LabelMode::Right), m), (188.0 + 30.0, 2.0 * 48.0 + 20.0));
}

#[test]
fn header_forces_two_columns_unless_right_labels_and_card_adds_extra() {
    let m = &embedded_app().popup;
    let one = spec(2, 1, Some(HeaderPos::Top), false, LabelMode::None);
    assert_eq!(window_size_dip(&one, m), (2.0 * 48.0 + 30.0, 2.0 * 48.0 + 20.0 + 40.0));
    let card = spec(2, 1, Some(HeaderPos::Top), true, LabelMode::None);
    assert_eq!(window_size_dip(&card, m).1, 2.0 * 48.0 + 20.0 + 40.0 + 15.0);
    let right = spec(2, 1, Some(HeaderPos::Top), false, LabelMode::Right);
    assert_eq!(window_size_dip(&right, m).0, 188.0 + 30.0);
}

#[test]
fn pixel_size_scales_and_caps_height() {
    let m = &embedded_app().popup;
    let s = spec(5, 3, None, false, LabelMode::None);
    assert_eq!(window_size_px(&s, m, 1.5, 1000), (261, 174));
    let tall = spec(300, 3, None, false, LabelMode::None);
    assert_eq!(window_size_px(&tall, m, 1.0, 1000).1, 970);
}

#[test]
fn cells_are_centred_and_hit_test_respects_scroll() {
    let app = embedded_app();
    let s = spec(5, 3, None, false, LabelMode::None);
    let l = layout(&s, &app.popup, &app.popup_view, 174.0, 116.0);
    assert_eq!(l.cells.len(), 5);
    assert_eq!((l.cells[0].button.left, l.cells[0].button.top), (19.0, 14.0));
    assert_eq!(l.cells[0].icon.width(), 24.0);
    assert_eq!(l.cell_at(20.0, 15.0, 0.0), Some(0));
    assert_eq!(l.cell_at(20.0 + 48.0, 15.0 + 48.0, 0.0), Some(4));
    assert_eq!(l.cell_at(20.0, 15.0, 48.0), Some(3));
    assert_eq!(l.max_scroll, 0.0);
}

#[test]
fn header_top_and_bottom_place_band_and_card() {
    let app = embedded_app();
    let top = layout(&spec(3, 3, Some(HeaderPos::Top), true, LabelMode::None), &app.popup, &app.popup_view, 174.0, 123.0);
    let h = top.header.as_ref().unwrap();
    assert_eq!((h.band.top, h.band.bottom), (0.0, 40.0));
    assert_eq!(h.edit.width(), 13.0 + 20.0);
    assert_eq!(top.card.unwrap().0.top, 40.0);
    let bottom = layout(&spec(3, 3, Some(HeaderPos::Bottom), false, LabelMode::None), &app.popup, &app.popup_view, 174.0, 108.0);
    assert_eq!(bottom.header.unwrap().band.top, 68.0);
    assert_eq!(bottom.viewport.bottom, 68.0);
    assert!(bottom.card.is_none());
}

#[test]
fn label_rects_follow_templates() {
    let app = embedded_app();
    let b = layout(&spec(1, 1, None, false, LabelMode::Bottom), &app.popup, &app.popup_view, 94.0, 84.0);
    let c = b.cells[0];
    assert_eq!(c.icon.top - c.button.top, 6.0);
    assert_eq!(c.label.unwrap().width(), 52.0);
    let r = layout(&spec(1, 1, None, false, LabelMode::Right), &app.popup, &app.popup_view, 218.0, 68.0);
    let c = r.cells[0];
    assert_eq!(c.icon.left - c.button.left, 8.0);
    assert!(c.label.unwrap().right <= c.button.right);
}

#[test]
fn overflowing_grid_scrolls() {
    let app = embedded_app();
    let l = layout(&spec(30, 3, None, false, LabelMode::None), &app.popup, &app.popup_view, 174.0, 200.0);
    assert!(l.max_scroll > 0.0);
}

#[test]
fn spec_from_group_applies_defaults_and_card_rule() {
    let mut g = Group::named("Dev");
    g.path.insert("C:\\a.exe".into(), PathData::default());
    g.layout = Some("Card".into());
    let s = PopupSpec::from_group(&g);
    assert_eq!((s.columns, s.header, s.card, s.labels), (3, None, false, LabelMode::None));
    g.group_header = true;
    g.show_labels = Some(true);
    g.label_position = Some("Right".into());
    let s = PopupSpec::from_group(&g);
    assert_eq!((s.header, s.card, s.labels), (Some(HeaderPos::Top), true, LabelMode::Right));
}
