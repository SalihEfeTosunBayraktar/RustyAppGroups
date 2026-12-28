//! Sections inside a popup: which band each item sits in, and the band and cell rectangles.
//! Shelves stack bands as rows (each with the group's columns); columns put bands side by side.

use super::layout::{cell, CellLayout};
use super::metrics::{cell_size, plain_grid_width};
use super::spec::PopupSpec;
use crate::config::{PopupMetrics, PopupView, RgbaColor, SectionMetrics};
use crate::model::{Group, SectionStyle};
use crate::ui_common::RectF;

/// Non-empty bands in display order and the band of each display item.
#[derive(Debug, Clone, PartialEq)]
pub struct SectionPlan {
    pub columns: bool,
    /// Label of each band; empty = no label line.
    pub labels: Vec<String>,
    /// Optional user-chosen color per band (`None` = alternating theme tint).
    pub colors: Vec<Option<RgbaColor>>,
    pub band_of: Vec<usize>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SectionBand {
    pub rect: RectF,
    pub label: Option<(RectF, String)>,
    pub color: Option<RgbaColor>,
    /// Picks the alternating theme tint; a band keeps it while the search filters others away.
    pub tint: usize,
}

/// Bands of a sectioned popup plus how they are drawn.
#[derive(Debug, Clone, PartialEq)]
pub struct SectionBands {
    pub bands: Vec<SectionBand>,
    pub radius: f32,
    pub label_opacity: f32,
}

/// Plan for `group` with items in `display` order (paths); `None` when it has no sections.
pub fn plan(group: &Group, display: &[&str]) -> Option<SectionPlan> {
    let sections = group.sections();
    if sections.is_empty() {
        return None;
    }
    let raw: Vec<usize> = display.iter().map(|p| group.section_band(&sections, p)).collect();
    let used: Vec<usize> = (0..=sections.len()).filter(|b| raw.contains(b)).collect();
    let labels = used.iter().map(|b| b.checked_sub(1).map(|i| sections[i].name.trim().to_string()).unwrap_or_default()).collect();
    let colors = used
        .iter()
        .map(|b| b.checked_sub(1).and_then(|i| sections[i].color.as_deref()).and_then(|hex| RgbaColor::from_hex(hex).ok()))
        .collect();
    let band_of = raw.iter().map(|b| used.iter().position(|u| u == b).unwrap_or(0)).collect();
    Some(SectionPlan { columns: group.section_style() == SectionStyle::Columns, labels, colors, band_of })
}

impl SectionPlan {
    fn counts(&self) -> Vec<usize> {
        (0..self.labels.len()).map(|b| self.band_of.iter().filter(|x| **x == b).count()).collect()
    }

    fn label_h(&self, band: usize, s: &SectionMetrics) -> f32 {
        let any = if self.columns { self.labels.iter().any(|l| !l.is_empty()) } else { !self.labels[band].is_empty() };
        if any { s.label_height as f32 } else { 0.0 }
    }

    /// Band sizes (DIPs) for `spec`.
    fn band_sizes(&self, spec: &PopupSpec, m: &PopupMetrics) -> Vec<(f32, f32)> {
        let (cw, ch) = cell_size(spec.labels, m);
        let (s, pad2) = (&m.sections, m.sections.pad as f32 * 2.0);
        let counts = self.counts();
        let tallest = counts.iter().copied().max().unwrap_or(0) as f32;
        let shelf_w = plain_grid_width(spec, m) + pad2;
        counts
            .iter()
            .enumerate()
            .map(|(b, n)| match self.columns {
                true => (cw + pad2, self.label_h(b, s) + tallest * ch + pad2),
                false => (shelf_w, self.label_h(b, s) + (*n as u32).div_ceil(spec.columns) as f32 * ch + pad2),
            })
            .collect()
    }

    /// Grid size (DIPs) of all bands with their gaps.
    pub fn grid_size(&self, spec: &PopupSpec, m: &PopupMetrics) -> (f32, f32) {
        let sizes = self.band_sizes(spec, m);
        let gaps = sizes.len().saturating_sub(1) as f32 * m.sections.gap as f32;
        if self.columns {
            let w = sizes.iter().map(|s| s.0).sum::<f32>() + gaps;
            (w.max(plain_grid_width(spec, m)), sizes.iter().map(|s| s.1).fold(0.0, f32::max))
        } else {
            (sizes.first().map_or(0.0, |s| s.0), sizes.iter().map(|s| s.1).sum::<f32>() + gaps)
        }
    }

    /// Cells (indexed by display item) and bands, with the grid's top-left at `origin`.
    pub fn place(&self, spec: &PopupSpec, m: &PopupMetrics, v: &PopupView, origin: (f32, f32)) -> (Vec<CellLayout>, SectionBands) {
        let s = &m.sections;
        let (gap, pad) = (s.gap as f32, s.pad as f32);
        let mut at = origin;
        let mut bands = Vec::new();
        for (b, (w, h)) in self.band_sizes(spec, m).into_iter().enumerate() {
            let rect = RectF::from_xywh(at.0, at.1, w, h);
            let lh = self.label_h(b, s);
            let text = self.labels[b].clone();
            let label_rect = RectF::new(rect.left + s.label_inset as f32, rect.top + pad, rect.right - s.label_inset as f32, rect.top + pad + lh);
            let color = self.colors.get(b).copied().flatten();
            bands.push(SectionBand { rect, label: (!text.is_empty()).then_some((label_rect, text)), color, tint: b });
            at = if self.columns { (at.0 + w + gap, at.1) } else { (at.0, at.1 + h + gap) };
        }
        let mut seen = vec![0u32; bands.len()];
        let cells = self.band_of.iter().map(|&b| {
            let k = seen[b];
            seen[b] += 1;
            let (col, row) = if self.columns { (0, k) } else { (k % spec.columns, k / spec.columns) };
            let r = bands[b].rect;
            cell(spec, m, v, (col, row), (r.left + pad, r.top + pad + self.label_h(b, s)))
        });
        let cells = cells.collect();
        (cells, SectionBands { bands, radius: s.radius, label_opacity: s.label_opacity })
    }
}
