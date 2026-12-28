//! Draws the search field the name morphs into, the empty result and the keyboard selection.
//! Nothing is drawn until something is typed, the name is clicked or an arrow is pressed.

use windows::Win32::Graphics::Direct2D::{ID2D1RenderTarget, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE};

use super::draw::Scene;
use super::draw_cache::DrawCache;
use crate::ui_common::path_geometry::fill_icon;
use crate::ui_common::{d2d, dwrite, RectF};

/// Morph progress at which the name has faded out, and at which the field's contents start.
const NAME_UNTIL: f32 = 0.5;
const CONTENTS_FROM: f32 = 0.35;

/// Magnifier, typed text and caret in `area`; long text shows its end.
fn contents(rt: &ID2D1RenderTarget, cache: &DrawCache, s: &Scene, area: RectF, alpha: f32) {
    let cfg = &s.view.search;
    let glyph = RectF::from_xywh(area.left, area.center_y() - cfg.icon_size * 0.5, cfg.icon_size, cfg.icon_size);
    d2d::set_color(&cache.brush, s.look.palette.text_secondary, alpha);
    fill_icon(rt, &cache.search_glyph, cfg.icon_view_box, glyph, &cache.brush);
    let text = RectF::new(glyph.right + cfg.gap, area.top, area.right, area.bottom);
    let typed = dwrite::text_width(&cache.factory, s.keys.query, &cache.header);
    let back = (typed + cfg.caret_width - text.width()).max(0.0);
    // SAFETY: Clip pushed and popped here, between BeginDraw/EndDraw.
    unsafe { rt.PushAxisAlignedClip(&d2d::rect(text), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE) };
    d2d::set_color(&cache.brush, s.look.palette.text_primary, alpha);
    let line = RectF::new(text.left - back, text.top, text.left - back + typed + text.width(), text.bottom);
    d2d::text(rt, s.keys.query, &cache.header, line, &cache.brush);
    if s.field.caret {
        let caret = RectF::from_xywh(text.left - back + typed, area.center_y() - cfg.caret_height * 0.5, cfg.caret_width, cfg.caret_height);
        d2d::fill_rect(rt, caret, &cache.brush);
    }
    // SAFETY: Matches the push above.
    unsafe { rt.PopAxisAlignedClip() };
}

/// The field itself: a quiet rounded box.
pub fn field(rt: &ID2D1RenderTarget, cache: &DrawCache, s: &Scene, area: RectF, alpha: f32) {
    let radius = s.view.hover_radius;
    d2d::set_color(&cache.brush, s.look.palette.hover, alpha);
    d2d::fill_rounded(rt, area, radius, &cache.brush);
    d2d::set_color(&cache.brush, s.look.palette.border, alpha);
    d2d::stroke_rounded(rt, area.inset(0.5, 0.5), radius, 1.0, &cache.brush);
    // The text parts come in once the name is mostly gone, so they never cross it
    let late = ((alpha - CONTENTS_FROM) / (1.0 - CONTENTS_FROM)).max(0.0);
    contents(rt, cache, s, area.inset(s.view.search.pad, 0.0), late);
}

/// In the header: the name fades and slides out while the field comes in, in the same row.
pub fn header_morph(rt: &ID2D1RenderTarget, cache: &DrawCache, s: &Scene, title: RectF) {
    let (t, cfg) = (s.field.t, &s.view.search);
    if t < NAME_UNTIL {
        d2d::set_color(&cache.brush, s.look.palette.text_primary, 1.0 - t / NAME_UNTIL);
        d2d::text(rt, s.title, &cache.header, title.offset(-cfg.slide * t, 0.0), &cache.brush);
    }
    if t > 0.0 {
        let top = title.center_y() - cfg.field_height * 0.5;
        let area = RectF::new(title.left - cfg.pad, top, title.right - cfg.gap, top + cfg.field_height);
        field(rt, cache, s, area.offset(cfg.slide * (1.0 - t), 0.0), t);
    }
}

/// Without a header the field slides down into the band the popup grew by.
pub fn band(rt: &ID2D1RenderTarget, cache: &DrawCache, s: &Scene) {
    let (t, cfg) = (s.field.t, &s.view.search);
    if s.layout.header.is_some() || t <= 0.0 {
        return;
    }
    let clip = RectF::new(0.0, 0.0, s.layout.width, s.field.shift);
    let top = s.field.extra * (t - 1.0) + (s.field.extra - cfg.field_height) * 0.5;
    let area = RectF::from_xywh(cfg.band_margin, top, s.layout.width - cfg.band_margin * 2.0, cfg.field_height);
    // SAFETY: Clip pushed and popped here, between BeginDraw/EndDraw.
    unsafe { rt.PushAxisAlignedClip(&d2d::rect(clip), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE) };
    field(rt, cache, s, area, t);
    // SAFETY: Matches the push above.
    unsafe { rt.PopAxisAlignedClip() };
}

/// Drawn after the grid.
pub fn overlay(rt: &ID2D1RenderTarget, cache: &DrawCache, s: &Scene) {
    if !s.keys.query.is_empty() && s.layout.cells.iter().all(|c| c.button.width() <= 0.0) {
        d2d::set_color(&cache.brush, s.look.palette.text_secondary, 1.0);
        d2d::text(rt, s.keys.no_match, &cache.note, s.layout.viewport, &cache.brush);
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
