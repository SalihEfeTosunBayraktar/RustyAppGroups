//! Draws a frame: background, header/body/footer nodes, drag ghost and insertion line.

use windows::Win32::Graphics::Direct2D::{ID2D1RenderTarget, ID2D1SolidColorBrush, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE};

use super::band_drag::band_drop;
use super::frame::{Area, Frame, Hit};
use super::images::{BitmapCache, ImageStore};
use super::input::{drop_index, Interaction};
use super::layout::NodeBox;
use super::resources::{Look, Resources};
use super::spec::Node;
use crate::config::{FormsConfig, RgbaColor};
use crate::ui_common::{d2d, RectF};

const CLEAR: RgbaColor = RgbaColor { r: 0.0, g: 0.0, b: 0.0, a: 0.0 };

pub struct Scene<'a> {
    pub frame: &'a Frame,
    pub inter: &'a Interaction,
    pub look: Look<'a>,
    pub cfg: &'a FormsConfig,
    pub res: &'a Resources,
}

pub struct Painter<'a> {
    pub rt: &'a ID2D1RenderTarget,
    pub brush: ID2D1SolidColorBrush,
    pub s: &'a Scene<'a>,
    pub bitmaps: &'a mut BitmapCache,
    pub store: &'a ImageStore,
    /// Multiplies every color's alpha (drag ghost).
    pub alpha: f32,
}

impl Painter<'_> {
    pub fn set(&self, c: RgbaColor) -> &ID2D1SolidColorBrush {
        d2d::set_color(&self.brush, c, self.alpha);
        &self.brush
    }

    pub fn hovered(&self, area: Area, node: usize) -> Option<Hit> {
        self.s.inter.hover.filter(|h| h.area == area && h.node == node)
    }

    pub fn pressed(&self, area: Area, node: usize) -> Option<Hit> {
        self.s.inter.pressed.filter(|h| h.area == area && h.node == node)
    }

    fn area(&mut self, area: Area) {
        let frame = self.s.frame;
        let dy = frame.offset(area, self.s.inter.scroll);
        let dragged = self.s.inter.drag.filter(|d| d.active && area == Area::Body).map(|d| d.node);
        let section = frame.section(area);
        for (i, (node, b)) in section.nodes.iter().zip(&section.boxes).enumerate() {
            let visible = area != Area::Body || (b.rect.bottom + dy > frame.viewport.top && b.rect.top + dy < frame.viewport.bottom);
            if visible && dragged != Some(i) {
                self.node(area, i, node, &shift(b, dy));
            }
        }
    }

    fn node(&mut self, area: Area, index: usize, node: &Node, b: &NodeBox) {
        let (p, f) = (self.s.look.palette, &self.s.res.formats);
        match node {
            Node::Title(t) => d2d::text(self.rt, t, &f.title, b.rect, self.set(p.text_primary)),
            Node::Section(t) => d2d::text(self.rt, t, &f.section, b.rect.inset(0.0, self.s.cfg.text_gap * 2.0), self.set(p.text_primary)),
            Node::Card(card) => self.card(area, index, card, b),
            Node::Toolbar(controls) => self.controls(area, index, controls, b),
            Node::Note { text, error } => {
                let color = if *error { self.s.look.forms.error } else { p.text_secondary };
                d2d::text(self.rt, text, &f.body, b.rect, self.set(color));
            }
            Node::Empty { title, hint } => {
                let (top, bottom) = (RectF { bottom: b.rect.center_y(), ..b.rect }, RectF { top: b.rect.center_y() + self.s.cfg.text_gap * 2.0, ..b.rect });
                d2d::text(self.rt, title, &f.empty_title, top, self.set(p.text_primary));
                d2d::text(self.rt, hint, &f.empty_hint, bottom, self.set(p.text_secondary));
            }
            Node::Link { text, .. } => {
                let color = if self.hovered(area, index).is_some() { self.s.look.forms.accent_hover } else { self.s.look.forms.accent };
                d2d::text(self.rt, text, &f.body, b.rect, self.set(color));
            }
        }
    }

    fn drag_overlay(&mut self) {
        let frame = self.s.frame;
        let Some(drag) = self.s.inter.drag.filter(|d| d.active) else { return };
        let dy = frame.offset(Area::Body, self.s.inter.scroll);
        if let Some(drop) = band_drop(frame, &drag, self.s.inter.scroll) {
            if let Some(b) = drop.highlight_header.and_then(|i| frame.body.boxes.get(i)) {
                self.stroke_rounded(b.rect.offset(0.0, dy), self.s.cfg.card_radius, self.s.look.forms.accent);
            }
            let left = frame.viewport.left + self.s.cfg.pad_x + if drop.indent { self.s.cfg.indent_x } else { 0.0 };
            let r = RectF::new(left, drop.line_y + dy - self.s.cfg.insert_line, frame.viewport.right - self.s.cfg.pad_x, drop.line_y + dy + self.s.cfg.insert_line);
            d2d::fill_rounded(self.rt, r, self.s.cfg.insert_line, self.set(self.s.look.forms.accent));
        } else if let Some(line) = insertion_y(frame, &drag, self.s.inter.scroll) {
            let r = RectF::new(frame.viewport.left + self.s.cfg.pad_x, line + dy - self.s.cfg.insert_line, frame.viewport.right - self.s.cfg.pad_x, line + dy + self.s.cfg.insert_line);
            d2d::fill_rounded(self.rt, r, self.s.cfg.insert_line, self.set(self.s.look.forms.accent));
        }
        let (Some(node), Some(b)) = (frame.body.nodes.get(drag.node), frame.body.boxes.get(drag.node)) else { return };
        self.alpha = self.s.cfg.drag_alpha;
        self.node(Area::Body, drag.node, node, &shift(b, dy + drag.cur.1 - drag.start.1));
        self.alpha = 1.0;
    }
}

/// Y (content coordinates) of the gap the dragged card would drop into.
fn insertion_y(frame: &Frame, drag: &super::input::Drag, scroll: f32) -> Option<f32> {
    let to = drop_index(frame, drag, scroll)?;
    let cards: Vec<&NodeBox> = frame.body.nodes.iter().zip(&frame.body.boxes)
        .filter(|(n, _)| matches!(n, Node::Card(c) if c.reorder.is_some_and(|(l, i)| l == drag.list && i != drag.from)))
        .map(|(_, b)| b)
        .collect();
    match cards.get(to) {
        Some(b) => Some(b.rect.top - 1.0),
        None => cards.last().map(|b| b.rect.bottom + 1.0),
    }
}

pub fn shift(b: &NodeBox, dy: f32) -> NodeBox {
    let mv = |r: RectF| r.offset(0.0, dy);
    NodeBox {
        rect: mv(b.rect),
        leading: b.leading.map(mv),
        text: mv(b.text),
        controls: b.controls.iter().map(|c| super::layout::ControlBox { rect: mv(c.rect), parts: c.parts.iter().map(|p| mv(*p)).collect() }).collect(),
    }
}

/// Draws the whole frame; call between BeginDraw and EndDraw.
pub fn draw(rt: &ID2D1RenderTarget, scene: &Scene, bitmaps: &mut BitmapCache, store: &ImageStore) -> windows::core::Result<()> {
    let surface = if scene.look.mica { CLEAR } else { scene.look.palette.surface };
    // SAFETY: Inside BeginDraw/EndDraw on a live target.
    unsafe {
        rt.Clear(Some(&d2d::color(surface)));
        rt.SetAntialiasMode(D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
    }
    let mut p = Painter { rt, brush: d2d::brush(rt, CLEAR)?, s: scene, bitmaps, store, alpha: 1.0 };
    p.area(Area::Header);
    // SAFETY: Balanced push/pop of an axis-aligned clip.
    unsafe { rt.PushAxisAlignedClip(&d2d::rect(scene.frame.viewport), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE) };
    p.area(Area::Body);
    p.drag_overlay();
    // SAFETY: Matches the push above.
    unsafe { rt.PopAxisAlignedClip() };
    p.area(Area::Footer);
    Ok(())
}
