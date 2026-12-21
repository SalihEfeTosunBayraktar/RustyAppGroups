//! Draws the preview surface on any D2D target: popup-like background, box hover fill, titles, tooltip text.

use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F;
use windows::Win32::Graphics::Direct2D::{ID2D1RenderTarget, ID2D1SolidColorBrush};
use windows::Win32::Graphics::DirectWrite::{
    IDWriteFactory, IDWriteTextFormat, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_METRICS,
};

use super::layout::ThumbLayout;
use crate::config::{Palette, PopupPalette, PreviewConfig, RgbaColor, ThemeConfig};
use crate::ui_common::{d2d, dwrite, RectF};

const OPAQUE: RgbaColor = RgbaColor { r: 0.0, g: 0.0, b: 0.0, a: 1.0 };
const MEASURE_LIMIT: f32 = 10_000.0;

/// Render-target bound resources of the preview.
pub struct Res {
    pub brush: ID2D1SolidColorBrush,
    pub title: IDWriteTextFormat,
    pub name: IDWriteTextFormat,
    pub path: IDWriteTextFormat,
}

/// Text formats (device independent); measured before a target exists.
pub struct Formats {
    pub title: IDWriteTextFormat,
    pub name: IDWriteTextFormat,
    pub path: IDWriteTextFormat,
}

impl Formats {
    pub fn new(dw: &IDWriteFactory, theme: &ThemeConfig, c: &PreviewConfig) -> windows::core::Result<Self> {
        let f = theme.font_family.as_str();
        let center = (DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
        let lead = (DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
        Ok(Self {
            title: dwrite::text_format(dw, f, c.title_font_size, DWRITE_FONT_WEIGHT_NORMAL, center.0, center.1)?,
            name: dwrite::text_format(dw, f, c.title_font_size, DWRITE_FONT_WEIGHT_SEMI_BOLD, lead.0, lead.1)?,
            path: dwrite::text_format(dw, f, c.path_font_size, DWRITE_FONT_WEIGHT_NORMAL, lead.0, lead.1)?,
        })
    }

    pub fn into_res(self, rt: &ID2D1RenderTarget) -> windows::core::Result<Res> {
        Ok(Res { brush: d2d::brush(rt, OPAQUE)?, title: self.title, name: self.name, path: self.path })
    }
}

/// Width and line height (DIPs) of one line of `text`.
pub fn measure(dw: &IDWriteFactory, format: &IDWriteTextFormat, text: &str) -> (f32, f32) {
    let wide: Vec<u16> = text.encode_utf16().collect();
    let mut m = DWRITE_TEXT_METRICS::default();
    // SAFETY: Live factory and format; the layout is local.
    let ok = unsafe { dw.CreateTextLayout(&wide, format, MEASURE_LIMIT, MEASURE_LIMIT).and_then(|l| l.GetMetrics(&mut m)) };
    if ok.is_err() {
        return (0.0, 0.0);
    }
    (m.widthIncludingTrailingWhitespace.ceil(), m.height.ceil())
}

pub enum Body<'a> {
    Thumbs { layout: &'a ThumbLayout, titles: &'a [String], hover: Option<usize> },
    Tooltip { name: &'a str, path: &'a str, size: (f32, f32), name_height: f32 },
}

pub struct Scene<'a> {
    pub body: Body<'a>,
    pub palette: &'a Palette,
    pub popup: &'a PopupPalette,
    pub accent_tint: Option<RgbaColor>,
    /// DWM paints the acrylic backdrop (else the opaque fallback surface is painted, as in the popup).
    pub backdrop: bool,
    pub cfg: &'a PreviewConfig,
    pub label_opacity: f32,
}

fn fill(rt: &ID2D1RenderTarget, res: &Res, r: RectF, c: RgbaColor) {
    d2d::set_color(&res.brush, c, 1.0);
    d2d::fill_rect(rt, r, &res.brush);
}

/// Same background rules as the popup: accent tint, acrylic tint, or opaque fallback.
fn background(rt: &ID2D1RenderTarget, res: &Res, s: &Scene, full: RectF) {
    if !s.backdrop {
        fill(rt, res, full, s.popup.fallback_surface);
    }
    match s.accent_tint {
        Some(tint) => fill(rt, res, full, tint),
        None if s.backdrop => fill(rt, res, full, s.popup.acrylic_tint),
        None => {}
    }
}

pub fn draw(rt: &ID2D1RenderTarget, res: &Res, s: &Scene) {
    // SAFETY: Called between BeginDraw/EndDraw.
    unsafe { rt.Clear(Some(&D2D1_COLOR_F::default())) };
    match &s.body {
        Body::Thumbs { layout, titles, hover } => {
            background(rt, res, s, RectF::new(0.0, 0.0, layout.width, layout.height));
            for (i, b) in layout.boxes.iter().enumerate() {
                if *hover == Some(i) {
                    d2d::set_color(&res.brush, s.palette.hover, 1.0);
                    d2d::fill_rounded(rt, b.frame, s.cfg.radius, &res.brush);
                }
                d2d::set_color(&res.brush, s.palette.text_primary, s.label_opacity);
                d2d::text(rt, titles.get(i).map_or("", String::as_str), &res.title, b.title, &res.brush);
            }
        }
        Body::Tooltip { name, path, size, name_height } => {
            let p = s.cfg.padding;
            background(rt, res, s, RectF::new(0.0, 0.0, size.0, size.1));
            let name_r = RectF::new(p, p, size.0 - p, p + name_height);
            d2d::set_color(&res.brush, s.palette.text_primary, 1.0);
            d2d::text(rt, name, &res.name, name_r, &res.brush);
            let path_r = RectF::new(p, name_r.bottom + s.cfg.tooltip_line_gap, size.0 - p, size.1 - p);
            d2d::set_color(&res.brush, s.palette.text_secondary, 1.0);
            d2d::text(rt, path, &res.path, path_r, &res.brush);
        }
    }
}
