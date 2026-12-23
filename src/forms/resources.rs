//! Device-independent drawing resources of a form window: text formats, glyph paths, colors.

use std::collections::HashMap;

use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat, DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_WEIGHT,
    DWRITE_FONT_WEIGHT_NORMAL, DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_PARAGRAPH_ALIGNMENT_FAR,
    DWRITE_PARAGRAPH_ALIGNMENT_NEAR, DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_METRICS,
};

use super::spec::Glyph;
use crate::config::{FormsConfig, FormsPalette, Palette, ThemeConfig};
use crate::ui_common::dwrite::text_format;
use crate::ui_common::svg_path::{parse, Seg};

pub struct Formats {
    pub title: IDWriteTextFormat,
    pub section: IDWriteTextFormat,
    pub body: IDWriteTextFormat,
    /// Body text sitting on the lower half of a two-line card.
    pub body_top: IDWriteTextFormat,
    pub caption_below: IDWriteTextFormat,
    pub caption: IDWriteTextFormat,
    pub center: IDWriteTextFormat,
    pub empty_title: IDWriteTextFormat,
    pub empty_hint: IDWriteTextFormat,
}

pub struct Resources {
    pub dwrite: IDWriteFactory,
    pub formats: Formats,
    glyphs: HashMap<&'static str, Vec<Seg>>,
}

/// Colors for one frame.
#[derive(Clone, Copy)]
pub struct Look<'a> {
    pub palette: &'a Palette,
    pub forms: &'a FormsPalette,
    /// The Mica backdrop shows through; no opaque surface is painted.
    pub mica: bool,
}

impl<'a> Look<'a> {
    pub fn of(theme: &'a ThemeConfig, dark: bool, mica: bool) -> Self {
        if dark {
            Self { palette: &theme.dark, forms: &theme.forms_dark, mica }
        } else {
            Self { palette: &theme.light, forms: &theme.forms_light, mica }
        }
    }
}

const ALL_GLYPHS: [Glyph; 13] = [
    Glyph::Search, Glyph::Refresh, Glyph::Add, Glyph::More, Glyph::Edit, Glyph::Close,
    Glyph::Grip, Glyph::Check, Glyph::Back, Glyph::Apps, Glyph::ChevronDown, Glyph::ChevronRight, Glyph::Palette,
];

fn formats(dw: &IDWriteFactory, family: &str, cfg: &FormsConfig) -> windows::core::Result<Formats> {
    let normal = DWRITE_FONT_WEIGHT_NORMAL;
    let (lead, mid) = (DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
    let f = |size: f32, weight: DWRITE_FONT_WEIGHT, align, para| text_format(dw, family, size, weight, align, para);
    Ok(Formats {
        title: f(cfg.title_font, DWRITE_FONT_WEIGHT(cfg.title_weight), lead, mid)?,
        section: f(cfg.section_font, DWRITE_FONT_WEIGHT(cfg.section_weight), lead, DWRITE_PARAGRAPH_ALIGNMENT_FAR)?,
        body: f(cfg.body_font, normal, lead, mid)?,
        body_top: f(cfg.body_font, normal, lead, DWRITE_PARAGRAPH_ALIGNMENT_FAR)?,
        caption_below: f(cfg.caption_font, normal, lead, DWRITE_PARAGRAPH_ALIGNMENT_NEAR)?,
        caption: f(cfg.caption_font, normal, lead, mid)?,
        center: f(cfg.body_font, normal, DWRITE_TEXT_ALIGNMENT_CENTER, mid)?,
        empty_title: f(cfg.section_font, DWRITE_FONT_WEIGHT(cfg.section_weight), DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_PARAGRAPH_ALIGNMENT_FAR)?,
        empty_hint: f(cfg.body_font, normal, DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_PARAGRAPH_ALIGNMENT_NEAR)?,
    })
}

impl Resources {
    pub fn new(theme: &ThemeConfig, cfg: &FormsConfig) -> windows::core::Result<Self> {
        // SAFETY: Creates a shared DirectWrite factory.
        let dwrite: IDWriteFactory = unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)? };
        let formats = formats(&dwrite, &theme.font_family, cfg)?;
        let glyphs = ALL_GLYPHS.iter().map(|g| (g.key(), cfg.glyphs.get(g.key()).map(|d| parse(d)).unwrap_or_default())).collect();
        Ok(Self { dwrite, formats, glyphs })
    }

    pub fn glyph(&self, g: Glyph) -> &[Seg] {
        self.glyphs.get(g.key()).map(Vec::as_slice).unwrap_or(&[])
    }

    /// Advance width of `text` in `format` (DIPs), used to place the caret.
    pub fn text_width(&self, format: &IDWriteTextFormat, text: &str) -> f32 {
        let wide: Vec<u16> = text.encode_utf16().collect();
        let mut metrics = DWRITE_TEXT_METRICS::default();
        // SAFETY: Live factory and format; the layout is local.
        unsafe {
            self.dwrite
                .CreateTextLayout(&wide, format, f32::MAX, f32::MAX)
                .and_then(|l| l.GetMetrics(&mut metrics))
                .map(|_| metrics.widthIncludingTrailingWhitespace)
                .unwrap_or(0.0)
        }
    }
}
