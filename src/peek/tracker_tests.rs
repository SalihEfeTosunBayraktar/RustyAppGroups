use std::time::{Duration, Instant};

use indexmap::IndexMap;
use windows::Win32::Foundation::RECT;

use super::taskbar::Button;
use super::tracker::PeekTracker;
use super::worker::ProbeWorker;
use crate::config::ConfigBundle;
use crate::model::{Group, GroupStore};
use crate::shell::lnk_write::group_app_id;

const LOOKUP_MS: u64 = 40;
const BUTTON: RECT = RECT { left: 100, top: 1032, right: 144, bottom: 1080 };

/// A tracker whose "UI Automation" takes `LOOKUP_MS` and knows one button of group "Tools".
fn tracker() -> PeekTracker {
    let view = ConfigBundle::load_embedded().unwrap().app.popup_view;
    let aumid = group_app_id("Tools");
    let worker = ProbeWorker::spawn(move || {
        Some(move |at: (i32, i32)| {
            std::thread::sleep(Duration::from_millis(LOOKUP_MS));
            let on = at.0 >= BUTTON.left && at.0 < BUTTON.right && at.1 >= BUTTON.top && at.1 < BUTTON.bottom;
            on.then(|| Button { aumid: aumid.clone(), rect: BUTTON })
        })
    });
    let mut t = PeekTracker::with_worker(&view, worker);
    let mut store = GroupStore { groups: IndexMap::new() };
    store.add(Group::named("Tools"));
    t.set_groups(&store);
    t
}

fn wait_for(t: &mut PeekTracker, at: (i32, i32)) -> Option<String> {
    let end = Instant::now() + Duration::from_secs(2);
    loop {
        let g = t.group_at(at);
        if g.is_some() || Instant::now() > end {
            return g;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn slow_lookup_never_blocks_the_poll() {
    let mut t = tracker();
    let start = Instant::now();
    assert_eq!(t.group_at((120, 1050)), None, "the answer arrives on a later poll");
    assert!(start.elapsed() < Duration::from_millis(LOOKUP_MS / 2), "poll blocked {:?}", start.elapsed());
    assert_eq!(wait_for(&mut t, (120, 1050)).as_deref(), Some("Tools"));
    // Moving across other points asks again, still without blocking
    let start = Instant::now();
    assert_eq!(t.group_at((300, 1050)), None);
    assert!(start.elapsed() < Duration::from_millis(LOOKUP_MS / 2));
}

#[test]
fn cursor_jitter_at_the_button_edge_stays_on_the_button() {
    let mut t = tracker();
    assert_eq!(wait_for(&mut t, (120, 1050)).as_deref(), Some("Tools"));
    assert_eq!(t.group_at((146, 1050)).as_deref(), Some("Tools"), "2 px past the right edge");
    assert_eq!(t.group_at((99, 1031)).as_deref(), Some("Tools"), "1 px past the corner");
    assert_eq!(t.group_at((160, 1050)), None, "well past the edge is off the button");
}

#[test]
fn turning_peek_off_ends_the_lookup_thread_and_never_starts_one() {
    let view = ConfigBundle::load_embedded().unwrap().app.popup_view;
    let (alive, ended) = std::sync::mpsc::channel::<()>();
    // The lookup closure owns `alive`; it is dropped only when the worker thread returns
    let worker = ProbeWorker::spawn(move || {
        Some(move |_at: (i32, i32)| {
            let _keep = &alive;
            None
        })
    });
    let mut t = PeekTracker::with_worker(&view, worker);
    t.set_enabled(false);
    let gone = ended.recv_timeout(Duration::from_secs(2));
    assert_eq!(gone, Err(std::sync::mpsc::RecvTimeoutError::Disconnected), "worker thread still running");
    assert!(!t.enabled() && !t.has_worker());
    // While off, a poll does nothing at all: no taskbar classification, no new UI Automation thread
    t.tick(&mut NoTarget);
    assert!(!t.has_worker());
}

struct NoTarget;

impl super::tracker::PeekTarget for NoTarget {
    fn peek_status(&self) -> (bool, bool) {
        (false, false)
    }
    fn peek(&mut self, _: &str, _: (i32, i32)) {
        panic!("peek while disabled");
    }
    fn hide_peek(&mut self) {}
}
