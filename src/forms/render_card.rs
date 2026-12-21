//! Card drawing: rounded surface, leading image or glyph, title and description.

use windows::Win32::Graphics::Direct2D::{ID2D1Bitmap, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, D2D1_ROUNDED_RECT};

use super::frame::{Area, Target};
use super::layout::NodeBox;
use super::render::Painter;
use super::spec::{Card, Leading};
use crate::ui_common::path_geometry::fill_icon;
use crate::ui_common::{d2d, RectF};

impl Painter<'_> {
    pub fn stroke_rounded(&self, r: RectF, radius: f32, color: crate::config::RgbaColor) {
        let half = self.s.cfg.stroke * 0.5;
        let rr = D2D1_ROUNDED_RECT { rect: d2d::rect(r.inset(half, half)), radiusX: radius, radiusY: radius };
        // SAFETY: Inside BeginDraw/EndDraw.
        unsafe { self.rt.DrawRoundedRectangle(&rr, self.set(color), self.s.cfg.stroke, None) };
    }

    pub fn bitmap(&self, bmp: &ID2D1Bitmap, r: RectF) {
        // SAFETY: Inside BeginDraw/EndDraw; the bitmap belongs to this target.
        unsafe { self.rt.DrawBitmap(bmp, Some(&d2d::rect(r)), self.alpha, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None) };
    }

    pub fn card(&mut self, area: Area, index: usize, card: &Card, b: &NodeBox) {
        let (p, cfg, forms) = (self.s.look.palette, self.s.cfg, self.s.look.forms);
        d2d::fill_rounded(self.rt, b.rect, cfg.card_radius, self.set(p.card_fill));
        if let Some(tint) = card.tint {
            let soft = crate::config::RgbaColor { a: forms.section_color_alpha, ..tint };
            d2d::fill_rounded(self.rt, b.rect, cfg.card_radius, self.set(soft));
        }
        if let Some(bar) = card.accent_bar {
            let w = cfg.section_accent_w;
            let bar_r = RectF::new(b.rect.left + w, b.rect.top + w * 2.5, b.rect.left + w * 2.0, b.rect.bottom - w * 2.5);
            d2d::fill_rounded(self.rt, bar_r, w * 0.5, self.set(bar));
        }
        self.stroke_rounded(b.rect, cfg.card_radius, p.card_stroke);
        let interactive = card.id.is_some() || card.reorder.is_some();
        let on_card = |h: Option<crate::forms::frame::Hit>| h.is_some_and(|h| !matches!(h.target, Target::Control { .. }));
        if interactive && !card.dim && on_card(self.hovered(area, index)) {
            let fill = if on_card(self.pressed(area, index)) { p.pressed } else { p.hover };
            d2d::fill_rounded(self.rt, b.rect, cfg.card_radius, self.set(fill));
        }
        let base = self.alpha;
        if card.dim {
            self.alpha *= cfg.dim_alpha;
        }
        if let (Some(leading), Some(r)) = (&card.leading, b.leading) {
            self.leading(leading, r);
        }
        self.card_text(card, b.text);
        self.controls(area, index, &card.controls, b);
        self.alpha = base;
    }

    fn leading(&mut self, leading: &Leading, r: RectF) {
        match leading {
            Leading::Image(key) => {
                if let Some(bmp) = self.bitmaps.get(self.rt, key, self.store) {
                    self.bitmap(&bmp, r);
                } else {
                    let placeholder = self.s.look.forms.control_hover;
                    d2d::fill_rounded(self.rt, r, self.s.cfg.control_radius, self.set(placeholder));
                }
            }
            Leading::Glyph(g) => {
                let size = self.s.cfg.glyph_size;
                let segs = self.s.res.glyph(*g);
                fill_icon(self.rt, segs, self.s.cfg.glyph_view_box, r.centered(size, size), self.set(self.s.look.palette.text_primary));
            }
        }
    }

    fn card_text(&self, card: &Card, r: RectF) {
        let (p, f, gap) = (self.s.look.palette, &self.s.res.formats, self.s.cfg.text_gap);
        if card.desc.is_empty() {
            d2d::text(self.rt, &card.title, &f.body, r, self.set(p.text_primary));
            return;
        }
        let top = RectF { bottom: r.center_y() - gap * 0.5, ..r };
        let bottom = RectF { top: r.center_y() + gap * 0.5, ..r };
        d2d::text(self.rt, &card.title, &f.body_top, top, self.set(p.text_primary));
        d2d::text(self.rt, &card.desc, &f.caption_below, bottom, self.set(p.text_secondary));
    }
}
