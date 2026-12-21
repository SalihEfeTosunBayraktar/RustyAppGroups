//! Draws section bands under the cells: alternating soft tints, rounded, with an optional label.

use windows::Win32::Graphics::Direct2D::ID2D1RenderTarget;

use super::draw::Scene;
use super::draw_cache::DrawCache;
use crate::ui_common::d2d;

/// Bands of `s`, moved by `(dx, dy)` (content animation and scroll).
pub fn draw_bands(rt: &ID2D1RenderTarget, cache: &DrawCache, s: &Scene, (dx, dy): (f32, f32)) {
    let (Some(sections), tints) = (&s.layout.sections, &s.look.popup.section_tints) else { return };
    if tints.is_empty() {
        return;
    }
    let alpha = s.content.opacity;
    for (i, band) in sections.bands.iter().enumerate() {
        let color = match band.color {
            Some(c) => crate::config::RgbaColor { a: s.look.popup.section_color_alpha, ..c },
            None => tints[i % tints.len()],
        };
        d2d::set_color(&cache.brush, color, alpha);
        d2d::fill_rounded(rt, band.rect.offset(dx, dy), sections.radius, &cache.brush);
        if let (Some((rect, text)), Some(fmt)) = (&band.label, &cache.section) {
            d2d::set_color(&cache.brush, s.look.palette.text_secondary, alpha * sections.label_opacity);
            d2d::text(rt, text, fmt, rect.offset(dx, dy), &cache.brush);
        }
    }
}
