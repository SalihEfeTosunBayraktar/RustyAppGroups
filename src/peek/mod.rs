//! Taskbar peek (Q27): hovering a pinned group button shows that group's popup without a click.

pub mod logic;
pub mod taskbar;
pub mod tracker;

pub use tracker::{PeekTarget, PeekTracker, PEEK_TIMER};

#[cfg(test)]
mod taskbar_tests;
#[cfg(test)]
mod logic_tests;
