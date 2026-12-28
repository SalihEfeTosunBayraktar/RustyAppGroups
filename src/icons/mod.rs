//! Icon pipeline: STA extraction worker, PNG cache, grid composer, ICO writer.
#![allow(clippy::chunks_exact_to_as_chunks)]

pub mod bitmap;
pub mod cache;
pub mod error;
pub mod grid;
pub mod legacy;
pub mod ico;
pub mod outputs;
pub mod remote;
pub mod scaled;
pub mod service;
pub mod source;
pub mod worker;

mod shellicon;
mod wic;

#[cfg(test)]
mod icons_tests;
#[cfg(test)]
mod legacy_tests;
#[cfg(test)]
mod system_tests;

pub use bitmap::Bgra;
pub use error::IconError;
pub use outputs::GridItem;
pub use service::{IconOutput, IconService};
pub use wic::Wic;
#[cfg(test)]
pub use shellicon::shell_item_image;
