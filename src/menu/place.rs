//! Where the menu panel goes, in screen pixels.

use crate::popup::placement::IRect;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Anchor {
    /// Under a button (or at the pointer, as an empty rectangle), left edges aligned.
    Below(IRect),
    /// Up and left of the pointer (notification area icons).
    Above(i32, i32),
}

impl Anchor {
    pub fn at(x: i32, y: i32) -> Self {
        Self::Below(IRect { left: x, top: y, right: x, bottom: y })
    }

    /// The point that decides the monitor.
    pub fn point(self) -> (i32, i32) {
        match self {
            Self::Below(r) => (r.left, r.bottom),
            Self::Above(x, y) => (x, y),
        }
    }
}

/// Top-left of a `size` panel: flips to the other side where it does not fit, then stays on `work`.
pub fn place(anchor: Anchor, size: (i32, i32), work: IRect) -> (i32, i32) {
    let (w, h) = size;
    let (x, y) = match anchor {
        Anchor::Below(r) => (
            if r.left + w > work.right { r.right - w } else { r.left },
            if r.bottom + h > work.bottom { r.top - h } else { r.bottom },
        ),
        Anchor::Above(px, py) => (
            if px - w < work.left { px } else { px - w },
            if py - h < work.top { py } else { py - h },
        ),
    };
    (x.min(work.right - w).max(work.left), y.min(work.bottom - h).max(work.top))
}
