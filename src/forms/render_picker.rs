//! Gradient color picker: saturation/value field with a hue slider below it.

use windows::Win32::Graphics::Direct2D::Common::{D2D1_COLOR_F, D2D1_GRADIENT_STOP};
use windows::Win32::Graphics::Direct2D::{
    D2D1_EXTEND_MODE_CLAMP, D2D1_GAMMA_2_2, D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES, D2D1_ROUNDED_RECT,
};

use super::layout::ControlBox;
use super::render::Painter;
use crate::config::RgbaColor;
use crate::ui_common::hsv::Hsv;
use crate::ui_common::{d2d, RectF};

const WHITE: RgbaColor = RgbaColor { r: 1.0, g: 1.0, b: 1.0, a: 1.0 };
const BLACK: RgbaColor = RgbaColor { r: 0.0, g: 0.0, b: 0.0, a: 1.0 };
const HUE_STOPS: usize = 6;

impl Painter<'_> {
    pub(super) fn color_picker(&self, cb: &ControlBox, hsv: Hsv) {
        let [field, bar] = cb.parts[..] else { return };
        let (cfg, f) = (self.s.cfg, self.s.look.forms);
        let clear = |c: RgbaColor| RgbaColor { a: 0.0, ..c };
        let radius = cfg.control_radius;
        d2d::fill_rounded(self.rt, field, radius, self.set(hsv.pure()));
        self.gradient(field, radius, (field.left, field.top), (field.right, field.top), &[WHITE, clear(WHITE)]);
        self.gradient(field, radius, (field.left, field.top), (field.left, field.bottom), &[clear(BLACK), BLACK]);
        self.stroke_rounded(field, radius, f.control_border);

        let hues: Vec<RgbaColor> = (0..=HUE_STOPS).map(|i| Hsv { h: i as f32 / HUE_STOPS as f32, s: 1.0, v: 1.0 }.pure()).collect();
        self.gradient(bar, bar.height() * 0.5, (bar.left, bar.top), (bar.right, bar.top), &hues);

        self.knob(field, hsv.s, 1.0 - hsv.v, hsv.to_rgb());
        self.knob(bar, hsv.h, 0.5, hsv.pure());
    }

    fn knob(&self, area: RectF, x: f32, y: f32, color: RgbaColor) {
        let (cfg, r) = (self.s.cfg, self.s.cfg.picker_knob_r);
        let (cx, cy) = (area.left + area.width() * x, area.top + area.height() * y);
        self.circle(cx, cy, r, color);
        self.stroke_circle(cx, cy, r, cfg.insert_line, WHITE);
        self.stroke_circle(cx, cy, r + cfg.insert_line * 0.5, cfg.stroke, RgbaColor { a: cfg.dim_alpha, ..BLACK });
    }

    /// Evenly spaced linear gradient from `a` to `z`.
    fn gradient(&self, r: RectF, radius: f32, a: (f32, f32), z: (f32, f32), colors: &[RgbaColor]) {
        let last = colors.len().saturating_sub(1).max(1) as f32;
        let stop = |(i, c): (usize, &RgbaColor)| -> D2D1_GRADIENT_STOP {
            let color: D2D1_COLOR_F = d2d::color(*c);
            D2D1_GRADIENT_STOP { position: i as f32 / last, color }
        };
        let stops: Vec<D2D1_GRADIENT_STOP> = colors.iter().enumerate().map(stop).collect();
        let line = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: d2d::point(a.0, a.1), endPoint: d2d::point(z.0, z.1) };
        let rr = D2D1_ROUNDED_RECT { rect: d2d::rect(r), radiusX: radius, radiusY: radius };
        // SAFETY: Inside BeginDraw/EndDraw; the stops outlive the calls.
        unsafe {
            let Ok(list) = self.rt.CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP) else { return };
            if let Ok(brush) = self.rt.CreateLinearGradientBrush(&line, None, &list) {
                self.rt.FillRoundedRectangle(&rr, &brush);
            }
        }
    }
}
