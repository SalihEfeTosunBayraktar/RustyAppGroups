//! Dropping files onto an item of the open popup (Q46): which apps can open them, the OLE drop
//! target, and the launch. File names are untrusted text: no shell ever reads them.

pub mod facts;
pub mod lookup;
pub mod open;
pub mod paint;
pub mod quote;
mod registry;
pub mod support;
pub mod target;
mod window_drop;

#[cfg(test)]
mod drop_tests;

pub use window_drop::{DropState, LEAVE_TIMER};
