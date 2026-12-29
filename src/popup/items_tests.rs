use std::time::{Duration, Instant};

use super::anim::*;
use super::guard::*;
use super::items::*;
use super::reorder::*;
use crate::model::{Group, PathData};

fn data(tooltip: Option<&str>) -> PathData {
    PathData { tooltip: tooltip.map(String::from), ..PathData::default() }
}

fn group() -> Group {
    let mut g = Group::named("G");
    g.path.insert(r"C:\Tools\zeta.exe".into(), data(None));
    g.path.insert(r"C:\Tools\alpha.url".into(), data(Some("beta")));
    g.path.insert(r"C:\Groups\Sub.lnk".into(), data(None));
    g
}

#[test]
fn title_prefers_tooltip_then_description_then_stem() {
    let describe = |_: &str| Some("Zeta Editor".to_string());
    assert_eq!(title_for(r"C:\a.exe", Some("Mine"), describe), "Mine");
    assert_eq!(title_for(r"C:\a.exe", Some("  "), describe), "Zeta Editor");
    assert_eq!(title_for(r"C:\a.lnk", None, describe), "a");
    assert_eq!(title_for(r"C:\a.exe", None, |_: &str| None), "a");
}

#[test]
fn subgroup_suffix_is_case_insensitive_and_trimmed() {
    let s = "- AppGroup Shortcut";
    assert_eq!(subgroup_name("Work - AppGroup Shortcut", s), Some("Work".into()));
    assert_eq!(subgroup_name("Work - appgroup shortcut", s), Some("Work".into()));
    assert_eq!(subgroup_name("Just a link", s), None);
    assert_eq!(subgroup_name("- AppGroup Shortcut", s), None);
}

#[test]
fn manual_keeps_order_alphabetical_sorts_by_title() {
    let mut g = group();
    let sub = |p: &str| p.ends_with("Sub.lnk").then(|| "Sub".to_string());
    let manual = build_items(&g, |_: &str| None, sub);
    assert_eq!(manual.iter().map(|i| i.title.as_str()).collect::<Vec<_>>(), ["zeta", "beta", "Sub"]);
    assert_eq!(manual[2].subgroup.as_deref(), Some("Sub"));
    g.sort_mode = Some("Alphabetical".into());
    let sorted = build_items(&g, |_: &str| None, sub);
    assert_eq!(sorted.iter().map(|i| i.title.as_str()).collect::<Vec<_>>(), ["beta", "Sub", "zeta"]);
}

#[test]
fn easing_curves_hit_their_ends() {
    assert_eq!(expo_out(1.0), 1.0);
    assert!((expo_out(0.5) - (1.0 - 2f64.powf(-5.0))).abs() < 1e-12);
    assert_eq!(circ_in(0.0), 0.0);
    assert_eq!(circ_in(1.0), 1.0);
    assert_eq!(circ_out(1.0), 1.0);
    assert_eq!(steps(200, 16), 12);
    assert_eq!(steps(10, 16), 1);
}

#[test]
fn slide_frames_end_exactly_and_move_monotonically() {
    let f = slide_frames((0, 1000), (0, 800), 12, expo_out);
    assert_eq!(f.len(), 12);
    assert_eq!(*f.last().unwrap(), (0, 800));
    assert!(f.windows(2).all(|w| w[1].1 <= w[0].1));
}

#[test]
fn content_animation_fades_and_settles() {
    let a = ContentAnim { fade_ms: 150, translate_ms: 350, horizontal: false, from: 40.0 };
    assert_eq!(a.at(0.0), ContentFrame { opacity: 0.0, dx: 0.0, dy: 40.0 });
    assert_eq!(a.at(150.0).opacity, 1.0);
    assert!(a.at(150.0).dy > 0.0);
    assert_eq!(a.at(350.0), ContentFrame::REST);
    assert_eq!(a.duration_ms(), 350);
    assert_eq!(reveal(75.0, 150), 0.5);
}

#[test]
fn peek_fade_out_goes_from_opaque_to_clear() {
    assert_eq!(fade_out(0.0, 100), 1.0);
    assert_eq!(fade_out(50.0, 100), 0.5);
    assert_eq!(fade_out(100.0, 100), 0.0);
    assert_eq!(fade_out(500.0, 100), 0.0);
    assert_eq!(fade_out(0.0, 0), 1.0);
}

#[test]
fn guard_ignores_same_group_and_waits_on_switch() {
    let (mut g, t0) = (OpenGuard::default(), Instant::now());
    assert_eq!(g.decide("A", t0, 400), Decision::Open);
    g.opened("A");
    assert_eq!(g.decide("a", t0, 400), Decision::Ignore);
    assert_eq!(g.decide("B", t0, 400), Decision::AfterClose);
    g.closing(t0);
    assert_eq!(g.decide("A", t0 + Duration::from_millis(100), 400), Decision::Ignore);
    assert_eq!(g.decide("B", t0, 400), Decision::AfterClose);
    g.closed();
    assert_eq!(g.decide("A", t0 + Duration::from_millis(399), 400), Decision::Ignore);
    assert_eq!(g.decide("A", t0 + Duration::from_millis(400), 400), Decision::Open);
    assert!(g.is_idle());
}

#[test]
fn unfocused_popup_closes_on_esc_or_a_press_outside() {
    let mut opening = DismissWatch::default();
    assert!(!opening.step(false, true, false), "the click that opened the popup is still down");
    assert!(!opening.step(false, true, false));
    assert!(!opening.step(false, false, false), "released: from now on presses count");
    assert!(!opening.step(false, false, false));
    assert!(!opening.step(false, true, true), "a press on the popup itself");
    assert!(opening.step(false, true, false));
    assert!(opening.step(true, false, true));
}

#[test]
fn focus_poll_respects_grace() {
    assert!(!chain_lost_focus(true, Duration::from_secs(5), 400));
    assert!(!chain_lost_focus(false, Duration::from_millis(100), 400));
    assert!(chain_lost_focus(false, Duration::from_millis(400), 400));
}

#[test]
fn reorder_moves_and_rebuilds_path_map() {
    let mut v = vec![0, 1, 2, 3];
    move_item(&mut v, 0, 2);
    assert_eq!(v, [1, 2, 0, 3]);
    move_item(&mut v, 3, 0);
    assert_eq!(v, [3, 1, 2, 0]);
    let g = group();
    let order = [r"C:\Groups\Sub.lnk".to_string(), r"C:\Tools\zeta.exe".to_string()];
    let keys: Vec<_> = reordered(&g, &order).keys().cloned().collect();
    assert_eq!(keys, [r"C:\Groups\Sub.lnk", r"C:\Tools\zeta.exe", r"C:\Tools\alpha.url"]);
    assert_eq!(reordered(&g, &order)[r"C:\Tools\alpha.url"].tooltip.as_deref(), Some("beta"));
}

#[test]
fn grid_icon_names_are_recognised() {
    assert_eq!(grid_of(r"C:\x\G\G_grid.ico"), Some(2));
    assert_eq!(grid_of(r"C:\x\G\G_grid3.ico"), Some(3));
    assert_eq!(grid_of(r"C:\x\G\G_regular.ico"), None);
}
