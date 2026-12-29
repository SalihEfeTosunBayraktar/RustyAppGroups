//! Drawing of the menu: soft shadow, rounded panel, rows with line icons.

use windows::Win32::Graphics::Direct2D::ID2D1RenderTarget;
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat, DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_WEIGHT_NORMAL,
    DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING,
};

use super::model::{Entry, Layout};
use crate::config::{ConfigBundle, FormsPalette, MenuView, Palette, RgbaColor};
use crate::ui_common::d2d::{brush, fill_rect, fill_rounded, stroke_rounded};
use crate::ui_common::dwrite::{text_format, text_width};
use crate::ui_common::path_geometry::fill_icon;
use crate::ui_common::svg_path::{parse, Seg};
use crate::ui_common::RectF;

/// Everything about one menu that stays while it is open.
pub struct Painter {
    pub view: MenuView,
    pub layout: Layout,
    labels: Vec<Option<(String, Vec<Seg>)>>,
    format: IDWriteTextFormat,
    palette: Palette,
    forms: FormsPalette,
}

impl Painter {
    pub fn new(cfg: &ConfigBundle, entries: &[Entry], dark: bool) -> windows::core::Result<Self> {
        let view = cfg.app.menu_view.clone();
        // SAFETY: Creates a shared DirectWrite factory.
        let dwrite: IDWriteFactory = unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)? };
        let format = text_format(&dwrite, &cfg.theme.font_family, view.font_size, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
        let widest = entries.iter().flatten().map(|i| text_width(&dwrite, &i.label, &format)).fold(0.0, f32::max);
        let layout = Layout::new(entries, widest, &view);
        let labels = entries
            .iter()
            .map(|e| e.as_ref().map(|i| (i.label.clone(), view.icons.get(i.icon).map(|d| parse(d)).unwrap_or_default())))
            .collect();
        let theme = &cfg.theme;
        let (palette, forms) = if dark { (&theme.dark, &theme.forms_dark) } else { (&theme.light, &theme.forms_light) };
        Ok(Self { view, layout, labels, format, palette: palette.clone(), forms: forms.clone() })
    }

    /// Size of the whole picture (panel plus shadow margin), DIPs.
    pub fn size(&self) -> (f32, f32) {
        let m = 2.0 * self.view.shadow;
        (self.layout.width + m, self.layout.height + m)
    }

    fn shadow(&self, rt: &ID2D1RenderTarget, panel: RectF) -> windows::core::Result<()> {
        let v = &self.view;
        let b = brush(rt, RgbaColor { r: 0.0, g: 0.0, b: 0.0, a: v.shadow_alpha })?;
        // Stacked, ever wider faint shapes add up to a soft edge
        let layers = v.shadow as u32;
        for i in 1..=layers {
            let spread = i as f32 * (v.shadow - v.shadow_drop) / layers as f32;
            fill_rounded(rt, panel.inset(-spread, -spread).offset(0.0, v.shadow_drop), v.radius + spread, &b);
        }
        Ok(())
    }

    /// Draws with `selected` highlighted; the target must have been cleared to transparent.
    pub fn draw(&self, rt: &ID2D1RenderTarget, selected: Option<usize>) -> windows::core::Result<()> {
        let v = &self.view;
        let panel = RectF::from_xywh(v.shadow, v.shadow, self.layout.width, self.layout.height);
        self.shadow(rt, panel)?;
        fill_rounded(rt, panel, v.radius, &brush(rt, self.palette.surface)?);
        fill_rounded(rt, panel, v.radius, &brush(rt, self.palette.card_fill)?);
        stroke_rounded(rt, panel.inset(0.5, 0.5), v.radius, 1.0, &brush(rt, self.palette.border)?);
        let (text, quiet) = (brush(rt, self.palette.text_primary)?, brush(rt, self.palette.text_secondary)?);
        let accent = brush(rt, self.forms.accent)?;
        for (i, (row, label)) in self.layout.rows.iter().zip(&self.labels).enumerate() {
            let row = row.offset(panel.left, panel.top);
            let Some((label, icon)) = label else {
                let y = row.center_y().floor();
                fill_rect(rt, RectF::new(row.left + v.row_pad, y, row.right - v.row_pad, y + 1.0), &brush(rt, self.palette.border)?);
                continue;
            };
            let on = selected == Some(i);
            if on {
                fill_rounded(rt, row, v.row_radius, &brush(rt, self.palette.hover)?);
                let pill = RectF::from_xywh(row.left, row.center_y() - v.pill_height * 0.5, v.pill_width, v.pill_height);
                fill_rounded(rt, pill, v.pill_width * 0.5, &accent);
            }
            let left = row.left + v.row_pad;
            let square = RectF::from_xywh(left, row.center_y() - v.icon_size * 0.5, v.icon_size, v.icon_size);
            fill_icon(rt, icon, v.icon_view_box, square, if on { &accent } else { &quiet });
            let words = RectF::new(square.right + v.icon_gap, row.top, row.right, row.bottom);
            crate::ui_common::d2d::text(rt, label, &self.format, words, &text);
        }
        Ok(())
    }
}
