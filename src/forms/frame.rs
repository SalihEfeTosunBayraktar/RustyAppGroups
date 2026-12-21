//! One laid-out frame: fixed header, scrolling body, fixed footer, and hit testing.

use super::layout::{layout_nodes, node_height, NodeBox};
use super::spec::{Control, Id, Node};
use crate::config::FormsConfig;
use crate::ui_common::RectF;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Area {
    Header,
    Body,
    Footer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Control { index: usize, part: usize },
    Leading,
    Card,
}

/// Something under the pointer: area, node index and the part of the node.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hit {
    pub area: Area,
    pub node: usize,
    pub target: Target,
}

#[derive(Debug, Clone, Default)]
pub struct Section {
    pub nodes: Vec<Node>,
    pub boxes: Vec<NodeBox>,
}

#[derive(Debug, Clone)]
pub struct Frame {
    pub header: Section,
    pub body: Section,
    pub footer: Section,
    pub viewport: RectF,
    pub content_height: f32,
    pub size: (f32, f32),
}

impl Frame {
    pub fn build(header: Vec<Node>, body: Vec<Node>, footer: Vec<Node>, size: (f32, f32), cfg: &FormsConfig) -> Self {
        let (w, h) = size;
        let (header_boxes, header_h) = layout_nodes(&header, w, cfg.pad_top, cfg);
        let header_h = if header.is_empty() { header_h } else { header_h + cfg.header_gap };
        let footer_h: f32 = footer.iter().map(|n| node_height(n, cfg)).sum();
        let footer_top = (h - cfg.pad_bottom - footer_h).max(cfg.pad_top + header_h);
        let (footer_boxes, _) = layout_nodes(&footer, w, footer_top, cfg);
        let viewport = RectF::new(0.0, cfg.pad_top + header_h, w, footer_top);
        let (body_boxes, content) = layout_nodes(&body, w, 0.0, cfg);
        Self {
            header: Section { nodes: header, boxes: header_boxes },
            body: Section { nodes: body, boxes: body_boxes },
            footer: Section { nodes: footer, boxes: footer_boxes },
            viewport,
            content_height: content + cfg.pad_bottom,
            size,
        }
    }

    pub fn section(&self, area: Area) -> &Section {
        match area {
            Area::Header => &self.header,
            Area::Body => &self.body,
            Area::Footer => &self.footer,
        }
    }

    pub fn max_scroll(&self) -> f32 {
        (self.content_height - self.viewport.height()).max(0.0)
    }

    /// Vertical offset that maps an area's coordinates to window coordinates.
    pub fn offset(&self, area: Area, scroll: f32) -> f32 {
        if area == Area::Body { self.viewport.top - scroll } else { 0.0 }
    }

    pub fn hit(&self, x: f32, y: f32, scroll: f32) -> Option<Hit> {
        let (area, ly) = if self.viewport.contains(x, y) {
            (Area::Body, y - self.viewport.top + scroll)
        } else if y < self.viewport.top {
            (Area::Header, y)
        } else {
            (Area::Footer, y)
        };
        let section = self.section(area);
        let node = section.boxes.iter().position(|b| b.rect.contains(x, ly))?;
        let b = &section.boxes[node];
        if let Some(index) = b.controls.iter().position(|c| c.rect.contains(x, ly)) {
            let part = b.controls[index].parts.iter().position(|p| p.contains(x, ly)).unwrap_or(0);
            return Some(Hit { area, node, target: Target::Control { index, part } });
        }
        let target = if b.leading.is_some_and(|l| l.contains(x, ly)) { Target::Leading } else { Target::Card };
        Some(Hit { area, node, target })
    }

    pub fn control(&self, hit: &Hit) -> Option<&Control> {
        let Target::Control { index, .. } = hit.target else { return None };
        controls_of(self.section(hit.area).nodes.get(hit.node)?)?.get(index)
    }

    /// Location of the control with `id` (first match).
    pub fn find(&self, id: Id) -> Option<(Area, usize, usize)> {
        [Area::Header, Area::Body, Area::Footer].into_iter().find_map(|area| {
            self.section(area).nodes.iter().enumerate().find_map(|(n, node)| {
                let i = controls_of(node)?.iter().position(|c| c.id() == Some(id))?;
                Some((area, n, i))
            })
        })
    }
}

pub fn controls_of(node: &Node) -> Option<&[Control]> {
    match node {
        Node::Card(c) => Some(&c.controls),
        Node::Toolbar(c) => Some(c),
        _ => None,
    }
}
