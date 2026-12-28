use windows::Win32::Graphics::Direct2D::Common::{D2D1_COLOR_F, D2D_POINT_2F, D2D_RECT_F};
use windows::Win32::Graphics::Direct2D::{
    ID2D1RenderTarget, ID2D1SolidColorBrush, D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_ROUNDED_RECT,
};
use windows::Win32::Graphics::DirectWrite::{IDWriteTextFormat, DWRITE_MEASURING_MODE_NATURAL};

use super::geom::RectF;
use crate::config::RgbaColor;

pub fn color(c: RgbaColor) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r: c.r, g: c.g, b: c.b, a: c.a }
}

pub fn rect(r: RectF) -> D2D_RECT_F {
    D2D_RECT_F { left: r.left, top: r.top, right: r.right, bottom: r.bottom }
}

pub fn point(x: f32, y: f32) -> D2D_POINT_2F {
    D2D_POINT_2F { x, y }
}

pub fn brush(rt: &ID2D1RenderTarget, c: RgbaColor) -> windows::core::Result<ID2D1SolidColorBrush> {
    // SAFETY: Valid render target and a stack color.
    unsafe { rt.CreateSolidColorBrush(&color(c), None) }
}

/// Sets a brush to `c` with its alpha multiplied by `opacity`.
pub fn set_color(b: &ID2D1SolidColorBrush, c: RgbaColor, opacity: f32) {
    let faded = RgbaColor { a: c.a * opacity, ..c };
    // SAFETY: Live brush owned by the caller.
    unsafe { b.SetColor(&color(faded)) };
}

pub fn fill_rect(rt: &ID2D1RenderTarget, r: RectF, b: &ID2D1SolidColorBrush) {
    // SAFETY: Called between BeginDraw/EndDraw.
    unsafe { rt.FillRectangle(&rect(r), b) };
}

pub fn fill_rounded(rt: &ID2D1RenderTarget, r: RectF, radius: f32, b: &ID2D1SolidColorBrush) {
    let rr = D2D1_ROUNDED_RECT { rect: rect(r), radiusX: radius, radiusY: radius };
    // SAFETY: Called between BeginDraw/EndDraw.
    unsafe { rt.FillRoundedRectangle(&rr, b) };
}

pub fn stroke_rounded(rt: &ID2D1RenderTarget, r: RectF, radius: f32, stroke: f32, b: &ID2D1SolidColorBrush) {
    let rr = D2D1_ROUNDED_RECT { rect: rect(r), radiusX: radius, radiusY: radius };
    // SAFETY: Called between BeginDraw/EndDraw.
    unsafe { rt.DrawRoundedRectangle(&rr, b, stroke, None) };
}

pub fn line(rt: &ID2D1RenderTarget, a: (f32, f32), z: (f32, f32), stroke: f32, b: &ID2D1SolidColorBrush) {
    // SAFETY: Called between BeginDraw/EndDraw.
    unsafe { rt.DrawLine(point(a.0, a.1), point(z.0, z.1), b, stroke, None) };
}

pub fn text(rt: &ID2D1RenderTarget, s: &str, format: &IDWriteTextFormat, r: RectF, b: &ID2D1SolidColorBrush) {
    let wide: Vec<u16> = s.encode_utf16().collect();
    // SAFETY: All COM objects are live for the call.
    unsafe { rt.DrawText(&wide, format, &rect(r), b, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL) };
}
