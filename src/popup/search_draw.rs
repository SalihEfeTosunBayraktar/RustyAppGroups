//! Draws the typed search (in the header, or a small pill without one), the empty result and the
//! keyboard selection. Nothing is drawn until something is typed or an arrow is pressed.

use windows::Win32::Graphics::Direct2D::ID2D1RenderTarget;

use super::draw::Scene;
use super::draw_cache::DrawCache;
use crate::ui_common::path_geometry::fill_icon;
use crate::ui_common::{d2d, dwrite, RectF};

/// Glyph and typed text inside `area`.
fn query_line(rt: &ID2D1RenderTarget, cache: &DrawCache, s: &Scene, area: RectF) {
    let cfg = &s.view.search;
    let glyph = RectF::from_xywh(area.left, area.center_y() - cfg.icon_size * 0.5, cfg.icon_size, cfg.icon_size);
    d2d::set_color(&cache.brush, s.look.palette.text_secondary, 1.0);
    fill_icon(rt, &cache.search_glyph, cfg.icon_view_box, glyph, &cache.brush);
    let text = RectF::new(glyph.right + cfg.gap, area.top, area.right, area.bottom);
    d2d::set_color(&cache.brush, s.look.palette.text_primary, 1.0);
    d2d::text(rt, s.keys.query, &cache.header, text, &cache.brush);
}

/// The header's title area holds the search while there is one.
pub fn in_header(rt: &ID2D1RenderTarget, cache: &DrawCache, s: &Scene, area: RectF) {
    query_line(rt, cache, s, area);
}

/// The pill of a popup without header, centred over the grid's top padding.
fn chip(rt: &ID2D1RenderTarget, cache: &DrawCache, s: &Scene) {
    let cfg = &s.view.search;
    let text_w = dwrite::text_width(&cache.factory, s.keys.query, &cache.header);
    let width = (text_w + cfg.icon_size + cfg.gap + cfg.chip_pad * 2.0 + 1.0).min(s.layout.width - cfg.chip_top * 2.0);
    let area = RectF::from_xywh((s.layout.width - width) * 0.5, cfg.chip_top, width, cfg.chip_height);
    d2d::set_color(&cache.brush, s.look.popup.fallback_surface, 1.0);
    d2d::fill_rounded(rt, area, cfg.chip_height * 0.5, &cache.brush);
    d2d::set_color(&cache.brush, s.look.palette.border, 1.0);
    d2d::stroke_rounded(rt, area, cfg.chip_height * 0.5, 1.0, &cache.brush);
    query_line(rt, cache, s, area.inset(cfg.chip_pad, 0.0));
}

/// Drawn after the grid.
pub fn overlay(rt: &ID2D1RenderTarget, cache: &DrawCache, s: &Scene) {
    if s.keys.query.is_empty() {
        return;
    }
    if s.layout.cells.iter().all(|c| c.button.width() <= 0.0) {
        d2d::set_color(&cache.brush, s.look.palette.text_secondary, 1.0);
        d2d::text(rt, s.keys.no_match, &cache.note, s.layout.viewport, &cache.brush);
    }
    if s.layout.header.is_none() {
        chip(rt, cache, s);
    }
}

/// Fill and outline of the item the keyboard is on.
pub fn selection(rt: &ID2D1RenderTarget, cache: &DrawCache, s: &Scene, i: usize, button: RectF, alpha: f32) {
    if s.keys.selected != Some(i) {
        return;
    }
    d2d::set_color(&cache.brush, s.look.palette.hover, alpha);
    d2d::fill_rounded(rt, button, s.view.hover_radius, &cache.brush);
    let cfg = &s.view.search;
    d2d::set_color(&cache.brush, s.look.palette.text_secondary, alpha * cfg.ring_opacity);
    let half = cfg.ring_width * 0.5;
    d2d::stroke_rounded(rt, button.inset(half, half), s.view.hover_radius, cfg.ring_width, &cache.brush);
}
