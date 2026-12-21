use std::time::{Duration, Instant};

use super::logic::{Command, PeekLogic, Seen};

const DELAY: u32 = 400;
const GRACE: u32 = 300;

fn on(group: &str) -> Seen {
    Seen { group: Some(group.into()), ..Seen::default() }
}

fn shown(group: Option<&str>, in_popup: bool) -> Seen {
    Seen { group: group.map(str::to_string), in_popup, peek_open: true, normal_open: false }
}

fn ms(t0: Instant, v: u64) -> Instant {
    t0 + Duration::from_millis(v)
}

/// Opens a peek of `group` at t0 + DELAY.
fn peeked(group: &str) -> (PeekLogic, Instant) {
    let (mut l, t0) = (PeekLogic::new(DELAY, GRACE), Instant::now());
    assert_eq!(l.step(&on(group), t0), None);
    assert_eq!(l.step(&on(group), ms(t0, 399)), None);
    assert_eq!(l.step(&on(group), ms(t0, 400)), Some(Command::Show(group.into())));
    (l, t0)
}

#[test]
fn hover_shows_only_after_the_delay_on_the_same_button() {
    let (mut l, t0) = (PeekLogic::new(DELAY, GRACE), Instant::now());
    l.step(&on("A"), t0);
    l.step(&on("B"), ms(t0, 300));
    assert_eq!(l.step(&on("B"), ms(t0, 650)), None, "moving to B restarts the delay");
    assert_eq!(l.step(&on("B"), ms(t0, 700)), Some(Command::Show("B".into())));
    let mut l = PeekLogic::new(DELAY, GRACE);
    l.step(&on("A"), t0);
    l.step(&Seen::default(), ms(t0, 200));
    assert_eq!(l.step(&on("A"), ms(t0, 500)), None, "leaving cancels");
    assert!(l.busy());
}

#[test]
fn leaving_both_hides_after_grace_and_popup_keeps_it() {
    let (mut l, t0) = peeked("A");
    assert_eq!(l.step(&shown(None, false), ms(t0, 500)), None);
    assert_eq!(l.step(&shown(None, true), ms(t0, 700)), None, "entering the popup keeps it");
    assert_eq!(l.step(&shown(None, true), ms(t0, 5000)), None);
    assert_eq!(l.step(&shown(None, false), ms(t0, 5100)), None, "grace restarts on each leave");
    assert_eq!(l.step(&shown(None, false), ms(t0, 5399)), None);
    assert_eq!(l.step(&shown(None, false), ms(t0, 5400)), Some(Command::Hide));
    assert!(!l.busy());
}

#[test]
fn another_group_button_switches_after_its_own_delay() {
    let (mut l, t0) = peeked("A");
    assert_eq!(l.step(&shown(Some("B"), false), ms(t0, 500)), Some(Command::Hide));
    let after = Seen { group: Some("B".into()), ..Seen::default() };
    assert_eq!(l.step(&after, ms(t0, 899)), None);
    assert_eq!(l.step(&after, ms(t0, 900)), Some(Command::Show("B".into())));
}

#[test]
fn a_click_or_close_is_not_followed_by_a_peek_until_the_cursor_leaves() {
    let (mut l, t0) = (PeekLogic::new(DELAY, GRACE), Instant::now());
    l.step(&on("A"), t0);
    let clicked = Seen { group: Some("A".into()), normal_open: true, ..Seen::default() };
    assert_eq!(l.step(&clicked, ms(t0, 100)), None);
    assert_eq!(l.step(&on("A"), ms(t0, 200)), None, "popup closed by a second click, cursor still on A");
    assert_eq!(l.step(&on("A"), ms(t0, 2000)), None);
    l.step(&Seen::default(), ms(t0, 2100));
    l.step(&on("A"), ms(t0, 2200));
    assert_eq!(l.step(&on("A"), ms(t0, 2600)), Some(Command::Show("A".into())));
    let (mut l, t0) = peeked("A");
    assert_eq!(l.step(&on("A"), ms(t0, 600)), None, "peek closed itself (Escape)");
    assert_eq!(l.step(&on("A"), ms(t0, 3000)), None);
}

#[test]
fn promotion_to_a_normal_popup_ends_the_peek_without_hiding() {
    let (mut l, t0) = peeked("A");
    let promoted = Seen { group: None, in_popup: true, peek_open: false, normal_open: true };
    assert_eq!(l.step(&promoted, ms(t0, 600)), None);
    assert_eq!(l.step(&Seen { normal_open: true, ..Seen::default() }, ms(t0, 5000)), None, "never hides a normal popup");
    assert!(!l.busy());
}
