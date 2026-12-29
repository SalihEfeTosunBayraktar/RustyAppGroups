//! Open/close bookkeeping: same-group re-request window, switch-waits-for-close, sub-popup grace.

use std::time::{Duration, Instant};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    /// Same group still open, closing, or hidden moments ago by this very click.
    Ignore,
    Open,
    /// Another popup is open or closing; open once it is gone.
    AfterClose,
}

#[derive(Debug, Default)]
pub struct OpenGuard {
    open: Option<String>,
    closing: Option<String>,
    last_hidden: Option<(String, Instant)>,
}

fn same(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

impl OpenGuard {
    pub fn decide(&self, group: &str, now: Instant, ignore_ms: u32) -> Decision {
        let window = Duration::from_millis(u64::from(ignore_ms));
        let recent = self.last_hidden.as_ref().is_some_and(|(g, t)| same(g, group) && now.saturating_duration_since(*t) < window);
        let busy_same = [&self.open, &self.closing].iter().any(|s| s.as_deref().is_some_and(|g| same(g, group)));
        if busy_same || recent {
            Decision::Ignore
        } else if self.open.is_some() || self.closing.is_some() {
            Decision::AfterClose
        } else {
            Decision::Open
        }
    }

    pub fn opened(&mut self, group: &str) {
        self.open = Some(group.to_string());
    }

    /// The popup starts closing (slide-out may follow); counts as hidden for the re-request window.
    pub fn closing(&mut self, now: Instant) {
        if let Some(g) = self.open.take() {
            self.last_hidden = Some((g.clone(), now));
            self.closing = Some(g);
        }
    }

    pub fn closed(&mut self) {
        self.closing = None;
    }

    pub fn is_idle(&self) -> bool {
        self.open.is_none() && self.closing.is_none()
    }
}

/// Presses seen while the popup has no focus; the click that opened it does not count.
#[derive(Debug, Default)]
pub struct DismissWatch {
    armed: bool,
}

impl DismissWatch {
    /// One poll; true when the popup must close. It arms once all keys and buttons were up.
    pub fn step(&mut self, esc: bool, button: bool, inside: bool) -> bool {
        if !self.armed {
            self.armed = !esc && !button;
            return false;
        }
        esc || (button && !inside)
    }
}

/// Focus-poll rule: close the chain when focus left it, unless a sub-popup opened within `grace_ms`.
pub fn chain_lost_focus(foreground_in_chain: bool, since_sub_open: Duration, grace_ms: u32) -> bool {
    !foreground_in_chain && since_sub_open >= Duration::from_millis(u64::from(grace_ms))
}
