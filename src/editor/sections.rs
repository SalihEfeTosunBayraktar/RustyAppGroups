//! Unified items & sections pane: collapsible bands (unsectioned on top, sections in order),
//! per-section color swatches, and item-page section selector.

use super::nodes::ItemCardOpts;
use super::screen::EditorScreen;
use super::*;
use crate::config::RgbaColor;
use crate::forms::{Card, Control, Glyph, Leading, Node};
use crate::model::{PathData, Section, SectionStyle};

pub(super) fn section_id(index: usize, part: Id) -> Id {
    SECTION_BASE + index as Id * ITEM_STRIDE + part
}

pub(super) fn section_of(id: Id) -> Option<(usize, Id)> {
    id.checked_sub(SECTION_BASE).filter(|r| *r < PICK_BASE - SECTION_BASE).map(|r| ((r / ITEM_STRIDE) as usize, r % ITEM_STRIDE))
}

pub(super) fn parse_color(raw: Option<&str>) -> Option<RgbaColor> {
    raw.and_then(|s| RgbaColor::from_hex(s).ok())
}

impl EditorScreen {
    /// Display name of section `index`: its name, else "Section n".
    fn section_label(&self, index: usize, section: &Section) -> String {
        let name = section.name.trim();
        if name.is_empty() { self.locale.format("editor.section_default", &[("n", &(index + 1).to_string())]) } else { name.to_string() }
    }

    /// Item description when displayed flat (no sections).
    pub(super) fn item_desc(&self, path: &str, data: &PathData) -> String {
        let sections = self.group.sections();
        match data.section().and_then(|id| sections.iter().enumerate().find(|(_, s)| s.id == id)) {
            Some((i, s)) => self.locale.format("editor.item_in_section", &[("section", &self.section_label(i, s)), ("path", path)]),
            None => path.to_string(),
        }
    }

    pub(super) fn unified_toolbar(&self, sections: &[Section]) -> Node {
        let mut tools = vec![
            Control::Button { id: ID_ADD, label: self.t("editor.add_item"), primary: false, enabled: true },
            Control::Button { id: ID_ADD_RUNNING, label: self.t("picker.open"), primary: false, enabled: true },
            Control::Button { id: ID_SECTION_ADD, label: self.t("editor.section_add"), primary: false, enabled: true },
        ];
        if !sections.is_empty() {
            let labels = vec![self.t("editor.section_shelves"), self.t("editor.section_columns")];
            let selected = Some(usize::from(self.group.section_style() == SectionStyle::Columns));
            tools.push(Control::Segmented { id: ID_SECTION_STYLE, labels, selected, enabled: true });
        }
        Node::Toolbar(tools)
    }

    /// Unsectioned band always on top, followed by each section in order.
    pub(super) fn sectioned_items_nodes(&self, sections: &[Section]) -> Vec<Node> {
        let mut nodes = Vec::new();
        if self.group.path.values().all(|d| d.section().is_none()) {
            nodes.push(Node::Note { text: self.t("editor.section_empty_drop"), error: false });
        }
        nodes.extend(self.band_nodes(sections, 0, None));
        for (i, section) in sections.iter().enumerate() {
            nodes.extend(self.band_nodes(sections, i + 1, Some((i, section))));
        }
        nodes
    }

    fn band_nodes(&self, sections: &[Section], band: usize, section: Option<(usize, &Section)>) -> Vec<Node> {
        let key = section.map(|(_, s)| s.id);
        let is_collapsed = self.collapsed.contains(&key);
        let members: Vec<(usize, (&String, &PathData))> = self
            .group
            .path
            .iter()
            .enumerate()
            .filter(|(_, (path, _))| self.group.section_band(sections, path) == band)
            .collect();
        let count = members.len().to_string();
        let accent = section.and_then(|(_, s)| parse_color(s.color.as_deref()));
        let mut nodes = vec![match section {
            None => self.unsectioned_header(is_collapsed, count),
            Some((i, s)) => self.section_header(i, s, is_collapsed, count, accent),
        }];
        if let Some((_, s)) = section {
            if self.color_picker == Some(s.id) {
                nodes.push(self.swatch_card(s, accent));
                if self.custom_open {
                    nodes.extend(self.custom_color_cards(accent));
                }
            }
        }
        if !is_collapsed {
            nodes.extend(members.into_iter().map(|(orig_i, (path, data))| {
                self.item_card(orig_i, path, data, ItemCardOpts { reorder: true, band: Some(band), in_band: true, accent })
            }));
        }
        nodes
    }

    fn unsectioned_header(&self, collapsed: bool, count: String) -> Node {
        let glyph = if collapsed { Glyph::ChevronRight } else { Glyph::ChevronDown };
        Node::Card(Card {
            id: Some(ID_SECTION_UNSECTIONED_TOGGLE),
            leading: Some(Leading::Glyph(glyph)),
            title: self.t("editor.section_none"),
            controls: vec![Control::Label(count)],
            band: Some((LIST_ITEMS, 0)),
            band_header: true,
            ..Card::default()
        })
    }

    fn section_header(&self, index: usize, section: &Section, collapsed: bool, count: String, accent: Option<RgbaColor>) -> Node {
        let glyph = if collapsed { Glyph::ChevronRight } else { Glyph::ChevronDown };
        let name = Control::Text {
            id: section_id(index, SECTION_NAME),
            text: section.name.clone(),
            placeholder: self.section_label(index, section),
            wide: true,
        };
        Node::Card(Card {
            id: Some(section_id(index, SECTION_TOGGLE)),
            leading: Some(Leading::Glyph(glyph)),
            controls: vec![
                name,
                Control::Label(count),
                Control::ColorDot { id: section_id(index, SECTION_COLOR), color: accent },
                Control::IconButton { id: section_id(index, SECTION_REMOVE), glyph: Glyph::Close },
            ],
            reorder: Some((LIST_SECTIONS, index)),
            band: Some((LIST_ITEMS, index + 1)),
            band_header: true,
            tint: accent,
            accent_bar: accent,
            ..Card::default()
        })
    }

    fn swatch_card(&self, section: &Section, accent: Option<RgbaColor>) -> Node {
        let mut colors = vec![None];
        colors.extend(self.section_colors.iter().map(|h| parse_color(Some(h))));
        let preset = section.color.as_deref().and_then(|c| self.section_colors.iter().position(|p| p.eq_ignore_ascii_case(c)));
        // A custom color selects no preset and shows on the picker button instead.
        let custom = if preset.is_none() { accent } else { None };
        let selected = if custom.is_some() { usize::MAX } else { preset.map_or(0, |p| p + 1) };
        Node::Card(Card {
            title: self.t("editor.section_color"),
            controls: vec![
                Control::Swatches { id: ID_SECTION_SWATCHES, colors, selected },
                Control::ColorDot { id: ID_SECTION_CUSTOM, color: custom },
            ],
            tint: accent,
            accent_bar: accent,
            indent: true,
            ..Card::default()
        })
    }

    fn custom_color_cards(&self, accent: Option<RgbaColor>) -> [Node; 2] {
        let card = |title: String, control: Control| {
            Node::Card(Card { title, controls: vec![control], tint: accent, accent_bar: accent, indent: true, ..Card::default() })
        };
        let code = Control::Text { id: ID_SECTION_HEX, text: self.custom_hex.clone(), placeholder: self.t("editor.section_color_hint"), wide: false };
        [card(String::new(), Control::ColorPicker { id: ID_SECTION_PICKER, hsv: self.custom_hsv }), card(self.t("editor.section_color_code"), code)]
    }

    /// "Section" card of the item page: no section, then one segment per section.
    pub(super) fn item_section_card(&self, index: usize) -> Option<Node> {
        let sections = self.group.sections();
        let (_, data) = self.group.path.get_index(index)?;
        if sections.is_empty() {
            return None;
        }
        let mut labels = vec![self.t("editor.section_none")];
        labels.extend(sections.iter().enumerate().map(|(i, s)| self.section_label(i, s)));
        let selected = data.section().and_then(|id| sections.iter().position(|s| s.id == id)).map_or(0, |p| p + 1);
        let control = Control::Segmented { id: ID_ITEM_SECTION, labels, selected: Some(selected), enabled: true };
        Some(Node::Card(Card { title: self.t("editor.section"), controls: vec![control], ..Card::default() }))
    }
}
