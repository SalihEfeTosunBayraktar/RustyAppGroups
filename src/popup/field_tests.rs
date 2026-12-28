use std::time::{Duration, Instant};

use super::field::{Field, Phase, Timing};

const T: Timing = Timing { morph: Duration::from_millis(100), idle: Duration::from_millis(4000) };

fn ms(start: Instant, n: u64) -> Instant {
    start + Duration::from_millis(n)
}

#[test]
fn closed_opening_empty_filled_closing() {
    let (mut f, t0) = (Field::default(), Instant::now());
    assert_eq!((f.phase(t0, T), f.progress(t0, T)), (Phase::Closed, 0.0));
    f.touched(false, t0, T);
    assert_eq!((f.phase(t0, T), f.progress(t0, T)), (Phase::Opening, 0.0));
    let half = f.progress(ms(t0, 50), T);
    assert!(half > 0.5 && half < 1.0, "eased out: {half}");
    assert_eq!((f.phase(ms(t0, 100), T), f.progress(ms(t0, 100), T)), (Phase::Empty, 1.0));
    f.touched(true, ms(t0, 200), T);
    assert_eq!(f.phase(ms(t0, 200), T), Phase::Filled);
    f.close(ms(t0, 300), T);
    assert_eq!((f.phase(ms(t0, 300), T), f.progress(ms(t0, 300), T)), (Phase::Closing, 1.0));
    assert_eq!((f.phase(ms(t0, 400), T), f.progress(ms(t0, 400), T)), (Phase::Closed, 0.0));
}

#[test]
fn an_empty_field_closes_after_the_idle_time_and_text_keeps_it() {
    let (mut f, t0) = (Field::default(), Instant::now());
    f.touched(false, t0, T);
    assert!(!f.expire(ms(t0, 3999), T));
    f.touched(true, ms(t0, 3999), T);
    assert!(!f.expire(ms(t0, 60_000), T), "text stays");
    f.touched(false, ms(t0, 60_000), T);
    assert!(!f.expire(ms(t0, 63_999), T), "cleared: the time starts again");
    assert!(f.expire(ms(t0, 64_000), T));
    assert!(!f.is_open() && !f.expire(ms(t0, 70_000), T));
}

#[test]
fn turning_round_mid_morph_does_not_jump() {
    let (mut f, t0) = (Field::default(), Instant::now());
    f.touched(false, t0, T);
    let at = ms(t0, 40);
    let before = f.progress(at, T);
    f.close(at, T);
    assert_eq!(f.progress(at, T), before);
    f.touched(true, ms(t0, 60), T);
    assert!(f.progress(ms(t0, 60), T) > 0.0 && f.progress(ms(t0, 160), T) == 1.0);
}

#[test]
fn without_animation_it_switches_at_once() {
    let (mut f, t0) = (Field::default(), Instant::now());
    let off = Timing { morph: Duration::ZERO, ..T };
    f.touched(false, t0, off);
    assert_eq!((f.phase(t0, off), f.progress(t0, off)), (Phase::Empty, 1.0));
    f.close(t0, off);
    assert_eq!((f.phase(t0, off), f.progress(t0, off)), (Phase::Closed, 0.0));
}
