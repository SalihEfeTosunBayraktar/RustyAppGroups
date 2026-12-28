//! Draws one popup frame on any D2D render target (window or offscreen).

use windows::Foundation::Numerics::Matrix3x2;
use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F;
use windows::Win32::Graphics::Direct2D::{ID2D1RenderTarget, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR};

use super::anim::ContentFrame;
use super::draw_cache::DrawCache;
use super::drop::paint::{drop_backdrop, DropView};
use super::layout::{CellLayout, PopupLayout};
use super::search_draw;
use crate::config::{Palette, PopupPalette, PopupView, RgbaColor};
use crate::ui_common::path_geometry::fill_icon;
use crate::ui_common::{d2d, RectF};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hit {
    Cell(usize),
    Edit,
    /// The group's name in the header: a click opens the search field.
    Name,
}

/// Colors for the frame: theme palette, popup palette, accent tint, and whether DWM paints a backdrop.
pub struct Look<'a> {
    pub palette: &'a Palette,
    pub popup: &'a PopupPalette,
    pub accent_tint: Option<RgbaColor>,
    pub backdrop: bool,
}

pub struct Scene<'a> {
    pub layout: &'a PopupLayout,
    pub title: &'a str,
    /// Item titles in display order.
    pub titles: &'a [String],
    pub look: Look<'a>,
    pub view: &'a PopupView,
    /// Per item: its app has an open window.
    pub running: &'a [bool],
    /// While files are dragged over the popup.
    pub drop: Option<DropView<'a>>,
    pub hover: Option<Hit>,
    pub pressed: Option<Hit>,
    pub scroll: f32,
    pub content: ContentFrame,
    /// Per item reveal opacity of its icon (1 = fully shown).
    pub reveal: &'a [f32],
    pub scale: f32,
    pub keys: KeyView<'a>,
    pub field: FieldView,
}

/// The search field's morph (Q42); the default is closed.
#[derive(Debug, Clone, Copy, Default)]
pub struct FieldView {
    /// 0 = the name, 1 = the field.
    pub t: f32,
    /// Height a popup without header grew by, and how far its content moved down (DIPs).
    pub extra: f32,
    pub shift: f32,
    pub caret: bool,
}

/// The typed search and the keyboard selection (Q42); the default draws neither.
#[derive(Debug, Clone, Copy, Default)]
pub struct KeyView<'a> {
    pub query: &'a str,
    pub selected: Option<usize>,
    /// Shown when the search matches nothing.
    pub no_match: &'a str,
}

pub fn draw(rt: &ID2D1RenderTarget, cache: &DrawCache, s: &Scene) {
    // SAFETY: Called between BeginDraw/EndDraw.
    unsafe {
        rt.Clear(Some(&D2D1_COLOR_F::default()));
    }
    let full = RectF::new(0.0, 0.0, s.layout.width, s.layout.height + s.field.extra);
    if let Some(tint) = s.look.accent_tint {
        if !s.look.backdrop {
            fill(rt, cache, full, s.look.popup.fallback_surface, 1.0);
        }
        fill(rt, cache, full, tint, 1.0);
    } else if s.look.backdrop {
        fill(rt, cache, full, s.look.popup.acrylic_tint, 1.0);
    } else {
        fill(rt, cache, full, s.look.popup.fallback_surface, 1.0);
    }
    search_draw::band(rt, cache, s);
    move_down(rt, snap(s.field.shift, s.scale));
    if let Some((card, line_y)) = s.layout.card {
        fill(rt, cache, card, s.look.palette.card_fill, 1.0);
        d2d::set_color(&cache.brush, s.look.palette.card_stroke, 1.0);
        d2d::line(rt, (card.left, line_y + 0.5), (card.right, line_y + 0.5), s.view.card_border, &cache.brush);
    }
    draw_header(rt, cache, s);
    draw_grid(rt, cache, s);
    search_draw::overlay(rt, cache, s);
    move_down(rt, 0.0);
}

fn move_down(rt: &ID2D1RenderTarget, y: f32) {
    // SAFETY: Called between BeginDraw/EndDraw; a plain translation.
    unsafe { rt.SetTransform(&Matrix3x2::translation(0.0, y)) };
}

fn fill(rt: &ID2D1RenderTarget, cache: &DrawCache, r: RectF, c: RgbaColor, opacity: f32) {
    d2d::set_color(&cache.brush, c, opacity);
    d2d::fill_rect(rt, r, &cache.brush);
}

fn state_fill(rt: &ID2D1RenderTarget, cache: &DrawCache, s: &Scene, hit: Hit, r: RectF, opacity: f32) {
    let color = if s.pressed == Some(hit) {
        s.look.palette.pressed
    } else if s.hover == Some(hit) {
        s.look.palette.hover
    } else {
        return;
    };
    d2d::set_color(&cache.brush, color, opacity);
    d2d::fill_rounded(rt, r, s.view.hover_radius, &cache.brush);
}

fn draw_header(rt: &ID2D1RenderTarget, cache: &DrawCache, s: &Scene) {
    let Some(h) = &s.layout.header else { return };
    state_fill(rt, cache, s, Hit::Edit, h.edit, 1.0);
    search_draw::header_morph(rt, cache, s, h.text);
    d2d::set_color(&cache.brush, s.look.palette.text_primary, 1.0);
    fill_icon(rt, &cache.edit_glyph, s.view.edit_icon_view_box, h.glyph, &cache.brush);
}

fn draw_grid(rt: &ID2D1RenderTarget, cache: &DrawCache, s: &Scene) {
    let vp = s.layout.viewport;
    // SAFETY: Clip pushed and popped within this function, between BeginDraw/EndDraw.
    unsafe { rt.PushAxisAlignedClip(&d2d::rect(vp), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE) };
    let (dx, dy) = (s.content.dx, s.content.dy - s.scroll);
    super::section_draw::draw_bands(rt, cache, s, (dx, dy));
    for (i, cell) in s.layout.cells.iter().enumerate() {
        draw_cell(rt, cache, s, i, cell, (dx, dy));
    }
    // SAFETY: Matches the push above.
    unsafe { rt.PopAxisAlignedClip() };
}

fn draw_cell(rt: &ID2D1RenderTarget, cache: &DrawCache, s: &Scene, i: usize, cell: &CellLayout, (dx, dy): (f32, f32)) {
    // Filtered away by the search
    if cell.button.width() <= 0.0 {
        return;
    }
    let mut alpha = s.content.opacity;
    if let Some(drop) = &s.drop {
        alpha *= drop_backdrop(rt, cache, s, drop, i, cell.button.offset(dx, dy), alpha);
    }
    search_draw::selection(rt, cache, s, i, cell.button.offset(dx, dy), alpha);
    state_fill(rt, cache, s, Hit::Cell(i), cell.button.offset(dx, dy), alpha);
    draw_icon(rt, cache, s, i, cell.icon.offset(dx, dy), alpha);
    if s.running.get(i) == Some(&true) {
        running_line(rt, cache, s, cell.icon.offset(dx, dy), alpha);
    }
    if let (Some(label), Some(fmt), Some(title)) = (cell.label, &cache.label, s.titles.get(i)) {
        d2d::set_color(&cache.brush, s.look.palette.text_primary, alpha * s.view.label_opacity);
        d2d::text(rt, title, fmt, label.offset(dx, dy), &cache.brush);
    }
}

/// The small line under the icon of a running app.
fn running_line(rt: &ID2D1RenderTarget, cache: &DrawCache, s: &Scene, icon: RectF, alpha: f32) {
    let cfg = &s.view.running;
    let top = snap(icon.bottom + cfg.gap, s.scale);
    let line = RectF::from_xywh(snap(icon.center_x() - cfg.width * 0.5, s.scale), top, cfg.width, cfg.height);
    d2d::set_color(&cache.brush, s.look.palette.text_secondary, alpha * cfg.opacity);
    d2d::fill_rounded(rt, line, cfg.height * 0.5, &cache.brush);
}

/// Snaps a DIP coordinate to the device pixel grid.
fn snap(v: f32, scale: f32) -> f32 {
    (v * scale).round() / scale
}

fn draw_icon(rt: &ID2D1RenderTarget, cache: &DrawCache, s: &Scene, i: usize, r: RectF, alpha: f32) {
    let reveal = s.reveal.get(i).copied().unwrap_or(1.0);
    match cache.icons.get(i).and_then(Option::as_ref) {
        Some((bitmap, w, h)) => {
            let (dw, dh) = (*w as f32 / s.scale, *h as f32 / s.scale);
            let c = r.centered(dw, dh);
            let dest = RectF::from_xywh(snap(c.left, s.scale), snap(c.top, s.scale), dw, dh);
            // SAFETY: Live bitmap created on this target; called between BeginDraw/EndDraw.
            unsafe { rt.DrawBitmap(bitmap, Some(&d2d::rect(dest)), alpha * reveal, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None) };
        }
        None => {
            d2d::set_color(&cache.brush, s.look.popup.placeholder, alpha);
            d2d::fill_rounded(rt, r, s.view.hover_radius, &cache.brush);
        }
    }
}
