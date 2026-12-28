//! Customize options and upstream's enable/disable rules.

use super::screen::EditorScreen;
use super::*;
use crate::config::{Choice, EditorConfig};
use crate::forms::{Card, Control, Node};
use crate::model::Group;
use crate::popup::items::is_alphabetical;

/// Which customize controls are enabled for `group`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rules {
    pub header: bool,
    pub header_position: bool,
    pub layout: bool,
    pub label_options: bool,
    pub reorder: bool,
}

/// Header needs more than one column; its position needs the header; the card layout needs
/// both; label size/position need labels; manual reorder is off when sorted alphabetically.
pub fn rules(group: &Group) -> Rules {
    let multi = group.columns() > 1;
    let header_on = multi && group.group_header;
    Rules { header: multi, header_position: header_on, layout: header_on, label_options: group.labels_shown(), reorder: !is_alphabetical(group) }
}

impl EditorScreen {
    fn segmented(&self, id: Id, choices: &[Choice], value: &str, enabled: bool) -> Control {
        let labels = choices.iter().map(|c| self.t(&c.label)).collect();
        Control::Segmented { id, labels, selected: Some(EditorConfig::index_of(choices, value)), enabled }
    }

    fn row(&self, key: &str, control: Control) -> Node {
        let dim = !control.enabled();
        Node::Card(Card { title: self.t(key), controls: vec![control], dim, ..Card::default() })
    }

    pub(super) fn customize_nodes(&self) -> Vec<Node> {
        let (g, e, r) = (&self.group, &self.app.editor, rules(&self.group));
        let sizes = &self.app.group_defaults.label_sizes;
        let size_labels = sizes.iter().map(|s| s.to_string()).collect();
        let size_index = sizes.iter().position(|s| *s == g.label_size());
        let mut nodes = vec![
            Node::Section(self.t("editor.customize")),
            self.row("editor.sort_mode", self.segmented(ID_SORT, &e.sort_modes, g.sort_mode(), true)),
            self.row("editor.columns", Control::Text { id: ID_COLUMNS, text: self.columns_text.clone(), placeholder: String::new(), wide: false }),
            self.row("editor.header", Control::Toggle { id: ID_HEADER, on: g.group_header, enabled: r.header }),
            self.row("editor.header_position", self.segmented(ID_HEADER_POS, &e.header_positions, g.header_position(), r.header_position)),
            self.row("editor.layout", self.segmented(ID_LAYOUT, &e.layouts, g.layout(), r.layout)),
            self.row("editor.show_labels", Control::Toggle { id: ID_LABELS, on: g.labels_shown(), enabled: true }),
            self.row("editor.label_size", Control::Segmented { id: ID_LABEL_SIZE, labels: size_labels, selected: size_index, enabled: r.label_options }),
            self.row("editor.label_position", self.segmented(ID_LABEL_POS, &e.label_positions, g.label_position(), r.label_options)),
            self.row("editor.show_on_tray", Control::Toggle { id: ID_TRAY, on: g.on_tray(), enabled: true }),
        ];
        nodes.extend(self.shortcut_nodes());
        nodes
    }

    /// Applies a customize control; `true` when `id` was one.
    pub(super) fn on_customize(&mut self, id: Id, option: usize) -> bool {
        let e = self.app.editor.clone();
        let pick = |choices: &[Choice]| choices.get(option).map(|c| c.value.clone());
        let g = &mut self.group;
        match id {
            ID_SORT => g.sort_mode = pick(&e.sort_modes),
            ID_HEADER => g.group_header = !g.group_header,
            ID_HEADER_POS => g.header_position = pick(&e.header_positions),
            ID_LAYOUT => g.layout = pick(&e.layouts),
            ID_LABELS => g.show_labels = Some(!g.labels_shown()),
            ID_LABEL_SIZE => g.label_size = self.app.group_defaults.label_sizes.get(option).copied(),
            ID_LABEL_POS => g.label_position = pick(&e.label_positions),
            ID_TRAY => g.show_on_tray = Some(!g.on_tray()),
            _ => return false,
        }
        true
    }

    /// Columns typed in: 1..=item count (at least 1).
    pub(super) fn on_columns(&mut self, text: String) {
        self.columns_auto = false;
        self.columns_text = text;
        let max = self.group.path.len().max(1) as i64;
        self.group.group_col = self.columns_text.trim().parse::<i64>().ok().filter(|c| (1..=max).contains(c)).or(Some(0));
    }
}
