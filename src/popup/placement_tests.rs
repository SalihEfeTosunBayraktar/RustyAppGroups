use super::placement::*;
use crate::config::embedded_app;

const MON: IRect = IRect { left: 0, top: 0, right: 1920, bottom: 1080 };

fn geo(work: IRect, scale: f32, auto_hide: bool) -> MonitorGeo {
    MonitorGeo { monitor: MON, work, scale, auto_hide, appbar_edge: Edge::Bottom }
}

fn bottom() -> MonitorGeo {
    geo(IRect { bottom: 1032, ..MON }, 1.0, false)
}

#[test]
fn bottom_taskbar_click_centres_above_work_area() {
    let p = &embedded_app().position;
    assert_eq!(place((800, 1050), (174, 116), &bottom(), p), (713, 1032 - 116 - 6));
}

#[test]
fn bottom_taskbar_click_near_edges_is_clamped() {
    let p = &embedded_app().position;
    assert_eq!(place((10, 1050), (174, 116), &bottom(), p).0, 0);
    assert_eq!(place((1915, 1050), (174, 116), &bottom(), p).0, 1920 - 174);
}

#[test]
fn click_off_taskbar_opens_above_cursor() {
    let p = &embedded_app().position;
    assert_eq!(place((500, 600), (174, 116), &bottom(), p), (413, 600 - 116 - 6));
    assert_eq!(place((500, 50), (174, 116), &bottom(), p).1, 6);
}

#[test]
fn top_taskbar_uses_top_spacing() {
    let p = &embedded_app().position;
    let g = geo(IRect { top: 48, ..MON }, 1.0, false);
    assert_eq!(g.taskbar_edge(), Edge::Top);
    assert_eq!(place((800, 20), (174, 116), &g, p), (713, 58));
}

#[test]
fn side_taskbars_centre_vertically_and_clamp() {
    let p = &embedded_app().position;
    let left = geo(IRect { left: 60, ..MON }, 1.0, false);
    assert_eq!(place((30, 500), (174, 116), &left, p), (66, 442));
    assert_eq!(place((30, 1075), (174, 116), &left, p).1, 1080 - 116 - 6);
    let right = geo(IRect { right: 1860, ..MON }, 1.0, false);
    assert_eq!(place((1890, 10), (174, 116), &right, p), (1860 - 174 - 6, 6));
}

#[test]
fn spacing_scales_with_dpi_and_auto_hide() {
    let p = &embedded_app().position;
    let hi = geo(IRect { bottom: 1008, ..MON }, 1.5, false);
    assert_eq!(place((800, 1050), (261, 174), &hi, p).1, 1008 - 174 - 9);
    let hidden = geo(MON, 1.0, true);
    assert_eq!(hidden.taskbar_edge(), Edge::Bottom);
    assert_eq!(place((800, 1070), (174, 116), &hidden, p).1, 1070 - 116 - 11);
    assert_eq!(place((800, 1080), (174, 116), &hidden, p).1, 1080 - 116 - 52);
}

#[test]
fn second_monitor_with_negative_origin() {
    let p = &embedded_app().position;
    let m = IRect { left: -2560, top: -200, right: 0, bottom: 1240 };
    let g = MonitorGeo { monitor: m, work: IRect { bottom: 1180, ..m }, scale: 1.25, auto_hide: false, appbar_edge: Edge::Bottom };
    assert_eq!(place((-1280, 1200), (218, 145), &g, p), (-1389, 1180 - 145 - 8));
    assert_eq!(place((-5, 1200), (218, 145), &g, p).0, -218);
}

#[test]
fn launched_from_taskbar_detection() {
    let v = &embedded_app().popup_view;
    assert!(launched_from_taskbar((800, 1050), &bottom(), v));
    assert!(!launched_from_taskbar((800, 1000), &bottom(), v));
    assert!(launched_from_taskbar((800, 500), &geo(MON, 1.0, true), v));
    assert!(!launched_from_taskbar((800, 500), &geo(MON, 1.0, false), v));
    assert!(launched_from_taskbar((100, 500), &geo(IRect { left: 60, ..MON }, 1.0, false), v));
}

#[test]
fn sub_popup_sits_beside_click_away_from_taskbar() {
    let p = &embedded_app().position;
    assert_eq!(place_sub((800, 900), (100, 80), &bottom(), p), (750, 810));
    assert_eq!(place_sub((800, 50), (100, 80), &bottom(), p).1, 0);
    let left = geo(IRect { left: 60, ..MON }, 1.0, false);
    assert_eq!(place_sub((200, 500), (100, 80), &left, p), (210, 460));
    assert_eq!(place_sub((1900, 500), (100, 80), &left, p).0, 1790);
    let right = geo(IRect { right: 1860, ..MON }, 1.0, false);
    assert_eq!(place_sub((1000, 500), (100, 80), &right, p).0, 890);
    let top = geo(IRect { top: 48, ..MON }, 1.0, false);
    assert_eq!(place_sub((800, 1050), (100, 80), &top, p).1, 1000);
}

#[test]
fn slide_origin_and_content_slide_point_away_from_taskbar() {
    let v = &embedded_app().popup_view;
    assert_eq!(slide_origin((100, 800), (174, 116), &bottom(), v), (100, 800 + 116 + 60));
    assert_eq!(slide_origin((66, 400), (174, 116), &geo(IRect { left: 60, ..MON }, 1.0, false), v), (66 - 174, 400));
    assert_eq!(slide_origin((10, 58), (174, 116), &geo(IRect { top: 48, ..MON }, 1.0, false), v), (10, 58 - 116));
    assert_eq!(content_slide(&bottom(), false, 40.0), (false, 40.0));
    assert_eq!(content_slide(&geo(IRect { right: 1860, ..MON }, 1.0, false), true, 40.0), (true, 40.0));
    assert_eq!(content_slide(&geo(IRect { top: 48, ..MON }, 1.0, false), true, 40.0), (false, -40.0));
}

#[test]
fn a_shortcut_key_popup_sits_in_the_middle_of_the_work_area() {
    let work = IRect { left: -1920, top: 40, right: 0, bottom: 1080 };
    let g = MonitorGeo { monitor: IRect { left: -1920, top: 0, right: 0, bottom: 1080 }, work, scale: 1.5, auto_hide: false, appbar_edge: Edge::Top };
    assert_eq!(super::placement::place_centered((300, 200), &g), (-1110, 460));
    assert_eq!(super::placement::place_centered((3000, 2000), &g), (-1920, 40), "too big: top left stays visible");
}
