//! Peek decisions without Win32: hover delay, leave grace, switching buttons, no re-peek after a click.

use std::time::{Duration, Instant};

/// What the tracker saw on one poll.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Seen {
    /// Group whose pinned taskbar button is under the cursor.
    pub group: Option<String>,
    /// The cursor is over our popup (or its hover preview).
    pub in_popup: bool,
    /// The peek popup is still open.
    pub peek_open: bool,
    /// A normal (clicked or promoted) popup is open or closing.
    pub normal_open: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Show(String),
    Hide,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Phase {
    Idle,
    Pending { group: String, since: Instant },
    Shown { group: String, left_at: Option<Instant> },
}

#[derive(Debug, Clone)]
pub struct PeekLogic {
    phase: Phase,
    delay: Duration,
    grace: Duration,
    /// Not peeked again until the cursor leaves this group's button (it was just clicked or closed).
    suppressed: Option<String>,
}

impl PeekLogic {
    pub fn new(delay_ms: u32, grace_ms: u32) -> Self {
        let ms = |v: u32| Duration::from_millis(u64::from(v));
        Self { phase: Phase::Idle, delay: ms(delay_ms), grace: ms(grace_ms), suppressed: None }
    }

    /// Whether anything is pending or shown (the tracker then polls fast).
    pub fn busy(&self) -> bool {
        self.phase != Phase::Idle
    }

    pub fn step(&mut self, seen: &Seen, now: Instant) -> Option<Command> {
        if self.suppressed.is_some() && self.suppressed != seen.group {
            self.suppressed = None;
        }
        if seen.normal_open {
            self.phase = Phase::Idle;
            self.suppressed = seen.group.clone();
            return None;
        }
        match std::mem::replace(&mut self.phase, Phase::Idle) {
            Phase::Idle => self.idle(seen, now),
            Phase::Pending { group, since } => self.pending(seen, group, since, now),
            Phase::Shown { group, left_at } => self.shown(seen, group, left_at, now),
        }
    }

    fn idle(&mut self, seen: &Seen, now: Instant) -> Option<Command> {
        if let Some(group) = seen.group.clone().filter(|g| self.suppressed.as_ref() != Some(g)) {
            self.phase = Phase::Pending { group, since: now };
        }
        None
    }

    fn pending(&mut self, seen: &Seen, group: String, since: Instant, now: Instant) -> Option<Command> {
        if seen.group.as_ref() != Some(&group) {
            return self.idle(seen, now);
        }
        if now.saturating_duration_since(since) >= self.delay {
            self.phase = Phase::Shown { group: group.clone(), left_at: None };
            return Some(Command::Show(group));
        }
        self.phase = Phase::Pending { group, since };
        None
    }

    fn shown(&mut self, seen: &Seen, group: String, left_at: Option<Instant>, now: Instant) -> Option<Command> {
        if !seen.peek_open {
            // Closed by the popup itself (Escape, item launched): wait until the cursor leaves the button
            self.suppressed = seen.group.clone();
            return None;
        }
        if seen.in_popup || seen.group.as_ref() == Some(&group) {
            self.phase = Phase::Shown { group, left_at: None };
            return None;
        }
        if seen.group.is_some() {
            self.idle(seen, now);
            return Some(Command::Hide);
        }
        let left = left_at.unwrap_or(now);
        if now.saturating_duration_since(left) >= self.grace {
            return Some(Command::Hide);
        }
        self.phase = Phase::Shown { group, left_at: Some(left) };
        None
    }
}
