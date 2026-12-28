//! How an item looks while files are dragged over the popup: glows, stays or fades.

use windows::Win32::Graphics::Direct2D::ID2D1RenderTarget;

use super::support::Support;
use crate::config::RgbaColor;
use crate::popup::draw::Scene;
use crate::popup::draw_cache::DrawCache;
use crate::ui_common::{d2d, RectF};

/// Which items can open the dragged files (Q46).
pub struct DropView<'a> {
    pub states: &'a [Support],
    pub over: Option<usize>,
    pub accent: RgbaColor,
}

/// The accent glow of an item that can open the files or is the drop target; returns the factor
/// the item's own opacity is drawn with (faded when it cannot).
pub fn drop_backdrop(rt: &ID2D1RenderTarget, cache: &DrawCache, s: &Scene, drop: &DropView, i: usize, button: RectF, alpha: f32) -> f32 {
    let cfg = &s.view.drop;
    let (state, over) = (drop.states.get(i).copied().unwrap_or(Support::Unknown), drop.over == Some(i));
    if state == Support::Cannot {
        return cfg.faded_opacity;
    }
    if state == Support::Can || over {
        d2d::set_color(&cache.brush, drop.accent, alpha * if over { cfg.over_opacity } else { cfg.glow_opacity });
        d2d::fill_rounded(rt, button, s.view.hover_radius, &cache.brush);
        d2d::set_color(&cache.brush, drop.accent, alpha);
        let half = cfg.glow_stroke * 0.5;
        d2d::stroke_rounded(rt, button.inset(half, half), s.view.hover_radius, cfg.glow_stroke, &cache.brush);
    }
    1.0
}
