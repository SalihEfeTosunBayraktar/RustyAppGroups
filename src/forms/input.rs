//! Pointer interaction over a frame: hover, press, click activation, scrolling and card drags.
//! Pure state machine; the window feeds it messages and forwards the produced events.

use super::band_drag::{band_drop, is_band_item_drag};
use super::frame::{Area, Frame, Hit, Target};
use super::screen::Event;
use super::spec::{Control, Id, Node};
use super::text_edit::TextFocus;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Drag {
    pub list: Id,
    pub from: usize,
    pub node: usize,
    pub start: (f32, f32),
    pub cur: (f32, f32),
    pub active: bool,
    /// Started on the leading image of a `drag_out` card.
    pub out: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Interaction {
    pub hover: Option<Hit>,
    pub pressed: Option<Hit>,
    pub scroll: f32,
    pub drag: Option<Drag>,
    pub text: Option<TextFocus>,
    /// Color picker part held by the pointer.
    pub picking: Option<Hit>,
}

/// Pointer position inside the held color picker part, clamped to its edges.
fn pick_event(frame: &Frame, hit: &Hit, x: f32, y: f32, scroll: f32) -> Option<Event> {
    let Some(Control::ColorPicker { id, .. }) = frame.control(hit) else { return None };
    let Target::Control { index, part } = hit.target else { return None };
    let area = frame.section(hit.area).boxes.get(hit.node)?.controls.get(index)?.parts.get(part)?;
    let ly = y - frame.offset(hit.area, scroll);
    let unit = |v: f32, from: f32, len: f32| if len > 0.0 { ((v - from) / len).clamp(0.0, 1.0) } else { 0.0 };
    Some(Event::Pick { id: *id, part, x: unit(x, area.left, area.width()), y: unit(ly, area.top, area.height()) })
}

fn activation(frame: &Frame, hit: &Hit) -> Option<Event> {
    if let Some(control) = frame.control(hit) {
        if !control.enabled() && !matches!(control, Control::IconButton { .. } | Control::Check { .. }) {
            return None;
        }
        let Target::Control { part, .. } = hit.target else { return None };
        return match control {
            Control::Segmented { id, .. } | Control::Swatches { id, .. } => Some(Event::Activate { id: *id, option: part }),
            Control::Text { .. } | Control::Images { .. } | Control::Label(_) | Control::ColorPicker { .. } => None,
            other => other.id().map(|id| Event::Activate { id, option: 0 }),
        };
    }
    match frame.section(hit.area).nodes.get(hit.node)? {
        Node::Link { id, .. } => Some(Event::Activate { id: *id, option: 0 }),
        Node::Card(card) if !card.dim => card.id.map(|id| Event::Activate { id, option: 0 }),
        _ => None,
    }
}

fn same_place(a: &Hit, b: &Hit) -> bool {
    a.area == b.area && a.node == b.node && std::mem::discriminant(&a.target) == std::mem::discriminant(&b.target)
        && match (a.target, b.target) {
            (Target::Control { index: i, part: p }, Target::Control { index: j, part: q }) => i == j && p == q,
            _ => true,
        }
}

impl Interaction {
    pub fn clamp_scroll(&mut self, frame: &Frame) {
        self.scroll = self.scroll.clamp(0.0, frame.max_scroll());
    }

    pub fn wheel(&mut self, frame: &Frame, notches: f32, step: f32) {
        self.scroll -= notches * step;
        self.clamp_scroll(frame);
    }

    /// Returns a `Pick` event when a color picker was pressed.
    pub fn mouse_down(&mut self, frame: &Frame, x: f32, y: f32) -> Option<Event> {
        let hit = frame.hit(x, y, self.scroll);
        self.pressed = hit;
        self.text = hit.as_ref().and_then(|h| match frame.control(h) {
            Some(Control::Text { id, text, .. }) => Some(TextFocus::at_end(*id, text)),
            _ => None,
        });
        self.drag = hit.and_then(|h| self.drag_start(frame, &h, (x, y)));
        self.picking = hit.filter(|h| matches!(frame.control(h), Some(Control::ColorPicker { .. })));
        self.picking.and_then(|h| pick_event(frame, &h, x, y, self.scroll))
    }

    fn drag_start(&self, frame: &Frame, hit: &Hit, at: (f32, f32)) -> Option<Drag> {
        if hit.area != Area::Body || matches!(hit.target, Target::Control { .. }) {
            return None;
        }
        let Some(Node::Card(card)) = frame.body.nodes.get(hit.node) else { return None };
        let (list, from) = card.reorder?;
        let out = card.drag_out && hit.target == Target::Leading;
        Some(Drag { list, from, node: hit.node, start: at, cur: at, active: false, out })
    }

    /// Returns a `DragOut` event once a drag-out passes the threshold, or `Pick` while a color picker is held.
    pub fn mouse_move(&mut self, frame: &Frame, x: f32, y: f32, threshold: f32) -> Option<Event> {
        self.hover = frame.hit(x, y, self.scroll);
        if let Some(held) = self.picking {
            return pick_event(frame, &held, x, y, self.scroll);
        }
        let drag = self.drag.as_mut()?;
        drag.cur = (x, y);
        let moved = (x - drag.start.0).abs().max((y - drag.start.1).abs()) >= threshold;
        if moved && drag.out {
            let event = Event::DragOut { list: drag.list, index: drag.from };
            (self.drag, self.pressed) = (None, None);
            return Some(event);
        }
        drag.active |= moved;
        None
    }

    pub fn mouse_up(&mut self, frame: &Frame, x: f32, y: f32) -> Option<Event> {
        self.picking = None;
        let pressed = self.pressed.take();
        if let Some(drag) = self.drag.take().filter(|d| d.active) {
            if is_band_item_drag(frame, &drag) {
                let drop = band_drop(frame, &drag, self.scroll)?;
                return Some(Event::MoveToBand { list: drag.list, from: drag.from, band: drop.band, slot: drop.slot });
            }
            let to = drop_index(frame, &drag, self.scroll)?;
            return (to != drag.from).then_some(Event::Reorder { list: drag.list, from: drag.from, to });
        }
        let released = frame.hit(x, y, self.scroll)?;
        pressed.filter(|p| same_place(p, &released)).and_then(|p| activation(frame, &p))
    }

    pub fn leave(&mut self) {
        self.hover = None;
    }
}

/// Target position of a dragged card among the cards of its list (pointer vs. card centres).
pub fn drop_index(frame: &Frame, drag: &Drag, scroll: f32) -> Option<usize> {
    let y = drag.cur.1 - frame.viewport.top + scroll;
    let mut count = 0;
    let mut any = false;
    for (node, b) in frame.body.nodes.iter().zip(&frame.body.boxes) {
        let Node::Card(card) = node else { continue };
        let Some((list, index)) = card.reorder else { continue };
        if list != drag.list || index == drag.from {
            continue;
        }
        any = true;
        if b.rect.center_y() < y {
            count += 1;
        }
    }
    any.then_some(count)
}
