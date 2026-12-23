//! Shared Direct2D / DirectWrite / DWM / theme helpers for the popup and the windows of Q5.

pub mod d2d;
pub mod dpi;
pub mod dwrite;
pub mod geom;
pub mod hsv;
pub mod offscreen;
pub mod path_geometry;
pub mod svg_path;
pub mod theme;
pub mod theme_registry;

#[cfg(test)]
mod theme_tests;

pub use geom::RectF;
