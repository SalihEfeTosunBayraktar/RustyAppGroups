//! Render-target bound resources of one popup: brush, text formats, edit glyph, icon bitmaps.

use windows::Win32::Graphics::Direct2D::Common::{D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_PIXEL_FORMAT, D2D_SIZE_U};
use windows::Win32::Graphics::Direct2D::{ID2D1Bitmap, ID2D1RenderTarget, ID2D1SolidColorBrush, D2D1_BITMAP_PROPERTIES};
use windows::Win32::Graphics::DirectWrite::{
    IDWriteFactory, IDWriteTextFormat, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    DWRITE_PARAGRAPH_ALIGNMENT_NEAR, DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;

use super::spec::{LabelMode, PopupSpec};
use crate::config::{PopupView, RgbaColor, ThemeConfig};
use crate::icons::Bgra;
use crate::ui_common::svg_path::{parse, Seg};
use crate::ui_common::{d2d, dwrite};

pub struct DrawCache {
    pub brush: ID2D1SolidColorBrush,
    pub header: IDWriteTextFormat,
    pub label: Option<IDWriteTextFormat>,
    /// Section band labels, only for sectioned popups.
    pub section: Option<IDWriteTextFormat>,
    pub edit_glyph: Vec<Seg>,
    pub search_glyph: Vec<Seg>,
    /// Centred caption text (empty search result).
    pub note: IDWriteTextFormat,
    /// Measures the search pill.
    pub factory: IDWriteFactory,
    /// Per item: bitmap and its pixel size.
    pub icons: Vec<Option<(ID2D1Bitmap, u32, u32)>>,
}

const OPAQUE: RgbaColor = RgbaColor { r: 0.0, g: 0.0, b: 0.0, a: 1.0 };

impl DrawCache {
    pub fn new(rt: &ID2D1RenderTarget, dw: &IDWriteFactory, theme: &ThemeConfig, v: &PopupView, spec: &PopupSpec) -> windows::core::Result<Self> {
        let family = theme.font_family.as_str();
        let header = dwrite::text_format(dw, family, v.header_font_size, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
        let label = match spec.labels {
            LabelMode::None => None,
            LabelMode::Bottom => Some(dwrite::text_format(dw, family, spec.label_size, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_PARAGRAPH_ALIGNMENT_NEAR)?),
            LabelMode::Right => Some(dwrite::text_format(dw, family, spec.label_size, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?),
        };
        let section = match spec.sections {
            Some(_) => Some(dwrite::text_format(dw, family, theme.font_sizes.caption, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?),
            None => None,
        };
        let note = dwrite::text_format(dw, family, theme.font_sizes.body, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
        Ok(Self {
            brush: d2d::brush(rt, OPAQUE)?, header, label, section, note, factory: dw.clone(), icons: vec![None; spec.items],
            edit_glyph: parse(&v.edit_icon_path), search_glyph: parse(&v.search.icon_path),
        })
    }

    /// Uploads straight-alpha pixels as the icon of item `index`.
    pub fn set_icon(&mut self, rt: &ID2D1RenderTarget, index: usize, img: &Bgra) {
        let Some(slot) = self.icons.get_mut(index) else { return };
        *slot = upload(rt, img).ok().map(|b| (b, img.width, img.height));
    }
}

fn upload(rt: &ID2D1RenderTarget, img: &Bgra) -> windows::core::Result<ID2D1Bitmap> {
    let props = D2D1_BITMAP_PROPERTIES {
        pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
        dpiX: 96.0,
        dpiY: 96.0,
    };
    let pm = img.premultiplied();
    // SAFETY: `pm` holds width * height * 4 bytes and outlives the call (D2D copies it).
    unsafe { rt.CreateBitmap(D2D_SIZE_U { width: img.width, height: img.height }, Some(pm.as_ptr().cast()), img.width * 4, &props) }
}
