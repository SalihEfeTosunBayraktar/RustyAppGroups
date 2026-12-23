//! Windows 11 style controls: toggle, segmented, text box, buttons, check box, icon strip.

use windows::Win32::Graphics::Direct2D::D2D1_ELLIPSE;

use super::frame::{Area, Target};
use super::layout::{ControlBox, NodeBox};
use super::render::Painter;
use super::spec::{Control, Glyph, ImageKey};
use crate::ui_common::path_geometry::fill_icon;
use crate::ui_common::{d2d, RectF};

#[derive(Clone, Copy, Default)]
struct State {
    hover: Option<usize>,
    pressed: bool,
    focused: bool,
}

impl Painter<'_> {
    fn state(&self, area: Area, node: usize, index: usize) -> State {
        let part_of = |h: Option<super::frame::Hit>| match h.map(|h| h.target) {
            Some(Target::Control { index: i, part }) if i == index => Some(part),
            _ => None,
        };
        let id = self.s.frame.section(area).nodes.get(node).and_then(super::frame::controls_of).and_then(|c| c.get(index)).and_then(Control::id);
        let focused = self.s.inter.text.is_some_and(|t| Some(t.id) == id);
        State { hover: part_of(self.hovered(area, node)), pressed: part_of(self.pressed(area, node)).is_some(), focused }
    }

    pub fn controls(&mut self, area: Area, node: usize, controls: &[Control], b: &NodeBox) {
        for (i, (c, cb)) in controls.iter().zip(&b.controls).enumerate() {
            let st = self.state(area, node, i);
            let base = self.alpha;
            if !c.enabled() && !matches!(c, Control::Images { .. } | Control::Label(_) | Control::Text { .. }) {
                self.alpha *= self.s.cfg.dim_alpha;
            }
            self.control(c, cb, st);
            self.alpha = base;
        }
    }

    fn control(&mut self, c: &Control, cb: &ControlBox, st: State) {
        match c {
            Control::Toggle { on, .. } => self.toggle(cb.rect, *on, st),
            Control::Segmented { labels, selected, .. } => self.segmented(cb, labels, *selected, st),
            Control::Text { text, placeholder, .. } => self.text_box(cb.rect, text, placeholder, st),
            Control::Button { label, primary, enabled, .. } => self.button(cb.rect, label, *primary && *enabled, st),
            Control::IconButton { glyph, .. } => self.icon_button(cb.rect, *glyph, st),
            Control::ColorDot { color, .. } => self.color_dot(cb.rect, *color, st),
            Control::Swatches { colors, selected, .. } => self.swatches(cb, colors, *selected, st),
            Control::ColorPicker { hsv, .. } => self.color_picker(cb, *hsv),
            Control::Check { on, .. } => self.check(cb.rect, *on),
            Control::Images { keys, more } => self.images(cb.rect, keys, more.as_deref()),
            Control::Label(t) => d2d::text(self.rt, t, &self.s.res.formats.caption, cb.rect, self.set(self.s.look.palette.text_secondary)),
        }
    }

    pub(super) fn circle(&self, x: f32, y: f32, r: f32, color: crate::config::RgbaColor) {
        let e = D2D1_ELLIPSE { point: d2d::point(x, y), radiusX: r, radiusY: r };
        // SAFETY: Inside BeginDraw/EndDraw.
        unsafe { self.rt.FillEllipse(&e, self.set(color)) };
    }

    fn toggle(&self, rect: RectF, on: bool, st: State) {
        let (cfg, f) = (self.s.cfg, self.s.look.forms);
        let pill = rect.centered(cfg.toggle_w, cfg.toggle_h);
        let radius = pill.height() * 0.5;
        let grow = if st.hover.is_some() { cfg.stroke } else { 0.0 };
        if on {
            d2d::fill_rounded(self.rt, pill, radius, self.set(if st.hover.is_some() { f.accent_hover } else { f.accent }));
            self.circle(pill.right - radius, pill.center_y(), cfg.knob_r + grow, f.on_accent);
        } else {
            d2d::fill_rounded(self.rt, pill, radius, self.set(if st.hover.is_some() { f.control_hover } else { f.control }));
            self.stroke_rounded(pill, radius, f.control_strong);
            self.circle(pill.left + radius, pill.center_y(), cfg.knob_r_off + grow, self.s.look.palette.text_secondary);
        }
    }

    fn segmented(&self, cb: &ControlBox, labels: &[String], selected: Option<usize>, st: State) {
        let (cfg, f, p) = (self.s.cfg, self.s.look.forms, self.s.look.palette);
        d2d::fill_rounded(self.rt, cb.rect, cfg.control_radius, self.set(f.control));
        for (i, (part, label)) in cb.parts.iter().zip(labels).enumerate() {
            let chosen = selected == Some(i);
            if chosen || st.hover == Some(i) {
                let fill = if st.pressed && !chosen { f.control_pressed } else { f.control_hover };
                d2d::fill_rounded(self.rt, *part, cfg.control_radius, self.set(fill));
            }
            if chosen {
                let pill = RectF::from_xywh(part.center_x() - cfg.segment_pill_w * 0.5, part.bottom - cfg.segment_pill_h - cfg.stroke * 2.0, cfg.segment_pill_w, cfg.segment_pill_h);
                d2d::fill_rounded(self.rt, pill, cfg.segment_pill_h * 0.5, self.set(f.accent));
            }
            d2d::text(self.rt, label, &self.s.res.formats.center, *part, self.set(if chosen { p.text_primary } else { p.text_secondary }));
        }
        self.stroke_rounded(cb.rect, cfg.control_radius, f.control_border);
    }

    fn text_box(&self, rect: RectF, text: &str, placeholder: &str, st: State) {
        let (cfg, f, p) = (self.s.cfg, self.s.look.forms, self.s.look.palette);
        let fill = if st.focused { p.surface } else if st.hover.is_some() { f.control_hover } else { f.control };
        d2d::fill_rounded(self.rt, rect, cfg.control_radius, self.set(fill));
        self.stroke_rounded(rect, cfg.control_radius, f.control_border);
        let inner = rect.inset(cfg.text_pad, 0.0);
        let format = &self.s.res.formats.body;
        if text.is_empty() {
            d2d::text(self.rt, placeholder, format, inner, self.set(p.text_secondary));
        } else {
            d2d::text(self.rt, text, format, inner, self.set(p.text_primary));
        }
        if !st.focused {
            return;
        }
        let line = RectF::new(rect.left + cfg.control_radius, rect.bottom - cfg.insert_line, rect.right - cfg.control_radius, rect.bottom);
        d2d::fill_rect(self.rt, line, self.set(f.accent));
        let caret = self.s.inter.text.map_or(0, |t| t.caret);
        let prefix: String = text.chars().take(caret).collect();
        let x = (inner.left + self.s.res.text_width(format, &prefix)).min(inner.right);
        let half = cfg.body_font * 0.6;
        d2d::fill_rect(self.rt, RectF::new(x, rect.center_y() - half, x + cfg.caret_w, rect.center_y() + half), self.set(p.text_primary));
    }

    fn button(&self, rect: RectF, label: &str, primary: bool, st: State) {
        let (cfg, f, p) = (self.s.cfg, self.s.look.forms, self.s.look.palette);
        let format = &self.s.res.formats.center;
        if primary {
            d2d::fill_rounded(self.rt, rect, cfg.control_radius, self.set(if st.hover.is_some() { f.accent_hover } else { f.accent }));
            d2d::text(self.rt, label, format, rect, self.set(f.on_accent));
            return;
        }
        let fill = if st.pressed { f.control_pressed } else if st.hover.is_some() { f.control_hover } else { f.control };
        d2d::fill_rounded(self.rt, rect, cfg.control_radius, self.set(fill));
        self.stroke_rounded(rect, cfg.control_radius, f.control_border);
        d2d::text(self.rt, label, format, rect, self.set(p.text_primary));
    }

    fn icon_button(&self, rect: RectF, glyph: Glyph, st: State) {
        let (cfg, f) = (self.s.cfg, self.s.look.forms);
        if st.hover.is_some() {
            d2d::fill_rounded(self.rt, rect, cfg.control_radius, self.set(if st.pressed { f.control_pressed } else { f.control_hover }));
        }
        let r = rect.centered(cfg.glyph_size, cfg.glyph_size);
        fill_icon(self.rt, self.s.res.glyph(glyph), cfg.glyph_view_box, r, self.set(self.s.look.palette.text_primary));
    }

    pub(super) fn stroke_circle(&self, x: f32, y: f32, r: f32, width: f32, color: crate::config::RgbaColor) {
        let e = D2D1_ELLIPSE { point: d2d::point(x, y), radiusX: r, radiusY: r };
        // SAFETY: Inside BeginDraw/EndDraw.
        unsafe { self.rt.DrawEllipse(&e, self.set(color), width, None) };
    }

    fn draw_dot(&self, rect: RectF, size: f32, color: Option<crate::config::RgbaColor>) {
        let (cx, cy, r) = (rect.center_x(), rect.center_y(), size * 0.5);
        match color {
            Some(c) => {
                self.circle(cx, cy, r, c);
                self.stroke_circle(cx, cy, r, self.s.cfg.stroke, self.s.look.forms.control_border);
            }
            None => {
                let f = self.s.look.forms;
                self.circle(cx, cy, r, f.control);
                self.stroke_circle(cx, cy, r, self.s.cfg.stroke, f.control_strong);
                let d = r * 0.55;
                d2d::line(self.rt, (cx - d, cy + d), (cx + d, cy - d), self.s.cfg.stroke, self.set(f.control_strong));
            }
        }
    }

    fn color_dot(&self, rect: RectF, color: Option<crate::config::RgbaColor>, st: State) {
        let (cfg, f) = (self.s.cfg, self.s.look.forms);
        if st.hover.is_some() {
            d2d::fill_rounded(self.rt, rect, cfg.control_radius, self.set(if st.pressed { f.control_pressed } else { f.control_hover }));
        }
        if color.is_some() {
            self.draw_dot(rect, cfg.color_dot_size, color);
        } else {
            let r = rect.centered(cfg.glyph_size, cfg.glyph_size);
            fill_icon(self.rt, self.s.res.glyph(Glyph::Palette), cfg.glyph_view_box, r, self.set(self.s.look.palette.text_primary));
        }
    }

    fn swatches(&self, cb: &ControlBox, colors: &[Option<crate::config::RgbaColor>], selected: usize, st: State) {
        let (cfg, f) = (self.s.cfg, self.s.look.forms);
        for (i, (part, color)) in cb.parts.iter().zip(colors).enumerate() {
            let dot = if selected == i { cfg.swatch_size - cfg.stroke * 5.0 } else { cfg.swatch_size - cfg.stroke * 2.0 };
            self.draw_dot(*part, dot, *color);
            if selected == i {
                self.stroke_circle(part.center_x(), part.center_y(), cfg.swatch_size * 0.5, cfg.insert_line, f.accent);
            } else if st.hover == Some(i) {
                self.stroke_circle(part.center_x(), part.center_y(), cfg.swatch_size * 0.5, cfg.stroke, f.control_strong);
            }
        }
    }

    fn check(&self, rect: RectF, on: bool) {
        let (cfg, f) = (self.s.cfg, self.s.look.forms);
        let r = rect.centered(cfg.check_size, cfg.check_size);
        if on {
            d2d::fill_rounded(self.rt, r, cfg.control_radius, self.set(f.accent));
            let g = r.centered(cfg.glyph_size, cfg.glyph_size);
            fill_icon(self.rt, self.s.res.glyph(Glyph::Check), cfg.glyph_view_box, g, self.set(f.on_accent));
        } else {
            d2d::fill_rounded(self.rt, r, cfg.control_radius, self.set(f.control));
            self.stroke_rounded(r, cfg.control_radius, f.control_strong);
        }
    }

    fn images(&mut self, rect: RectF, keys: &[ImageKey], more: Option<&str>) {
        let cfg = self.s.cfg;
        let mut x = rect.left;
        for key in keys {
            let r = RectF::from_xywh(x, rect.center_y() - cfg.row_icon * 0.5, cfg.row_icon, cfg.row_icon);
            if let Some(bmp) = self.bitmaps.get(self.rt, key, self.store) {
                self.bitmap(&bmp, r);
            }
            x += cfg.row_icon + cfg.row_icon_gap;
        }
        if let Some(more) = more {
            let r = RectF::new(x, rect.top, rect.right, rect.bottom);
            d2d::text(self.rt, more, &self.s.res.formats.caption, r, self.set(self.s.look.palette.text_secondary));
        }
    }
}
