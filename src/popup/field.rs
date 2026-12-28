//! The search field that the group's name morphs into (Q42). Pure state with the time passed in:
//! closed, opening, open and empty, with text, closing. The window side is `search_window`.

use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Closed,
    Opening,
    Empty,
    Filled,
    Closing,
}

#[derive(Debug, Clone, Copy)]
pub struct Timing {
    /// Zero switches at once (animations off).
    pub morph: Duration,
    /// How long an empty field stays.
    pub idle: Duration,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Field {
    open: bool,
    filled: bool,
    /// Start of the running morph and the progress it started from.
    morph_at: Option<Instant>,
    from: f32,
    idle_at: Option<Instant>,
}

impl Field {
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Open with nothing typed: the idle time is running.
    pub fn waiting(&self) -> bool {
        self.open && !self.filled
    }

    /// 0 = the name, 1 = the field.
    pub fn progress(&self, now: Instant, t: Timing) -> f32 {
        let target = if self.open { 1.0 } else { 0.0 };
        let Some(at) = self.morph_at.filter(|_| !t.morph.is_zero()) else { return target };
        let k = (now.saturating_duration_since(at).as_secs_f32() / t.morph.as_secs_f32()).min(1.0);
        self.from + (target - self.from) * (1.0 - (1.0 - k).powi(3))
    }

    pub fn animating(&self, now: Instant, t: Timing) -> bool {
        self.morph_at.is_some_and(|at| now.saturating_duration_since(at) < t.morph)
    }

    pub fn phase(&self, now: Instant, t: Timing) -> Phase {
        match (self.open, self.animating(now, t)) {
            (true, true) => Phase::Opening,
            (true, false) if self.filled => Phase::Filled,
            (true, false) => Phase::Empty,
            (false, true) => Phase::Closing,
            (false, false) => Phase::Closed,
        }
    }

    fn turn(&mut self, open: bool, now: Instant, t: Timing) {
        if self.open != open {
            self.from = self.progress(now, t);
            (self.open, self.morph_at) = (open, Some(now));
        }
    }

    /// Something was typed, erased or the name clicked: opens the field and restarts the idle time.
    pub fn touched(&mut self, has_text: bool, now: Instant, t: Timing) {
        self.turn(true, now, t);
        self.filled = has_text;
        self.idle_at = (!has_text).then_some(now);
    }

    pub fn close(&mut self, now: Instant, t: Timing) {
        self.turn(false, now, t);
        (self.filled, self.idle_at) = (false, None);
    }

    /// Closes a field that stayed empty for the idle time; true when it did.
    pub fn expire(&mut self, now: Instant, t: Timing) -> bool {
        let due = self.idle_at.is_some_and(|at| now.saturating_duration_since(at) >= t.idle);
        if due {
            self.close(now, t);
        }
        due
    }
}
