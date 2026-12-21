//! Per-item edit page: title, arguments, icon (browse / reset).

use super::screen::EditorScreen;
use super::*;
use crate::forms::{Card, Control, Glyph, ImageKey, Leading, Node};
use crate::model::PathData;
use crate::popup::items::title_for;
use crate::popup::version_info::file_description;

impl EditorScreen {
    fn item(&self, index: usize) -> Option<(&String, &PathData)> {
        self.group.path.get_index(index)
    }

    pub(super) fn item_mut(&mut self, index: usize) -> Option<&mut PathData> {
        self.group.path.get_index_mut(index).map(|(_, d)| d)
    }

    pub(super) fn item_nodes(&self, index: usize) -> Vec<Node> {
        let Some((path, data)) = self.item(index) else { return Vec::new() };
        let leading = Some(Leading::Image(ImageKey::new(path, data.icon.as_deref())));
        let text = |id, value: &Option<String>, key: &str| Control::Text { id, text: value.clone().unwrap_or_default(), placeholder: self.t(key), wide: true };
        let custom = data.icon.as_deref().filter(|i| !i.trim().is_empty());
        let mut nodes = vec![
            Node::Card(Card { leading: leading.clone(), title: title_for(path, data.tooltip.as_deref(), file_description), desc: path.clone(), ..Card::default() }),
            Node::Card(Card { title: self.t("editor.item_title"), controls: vec![text(ID_ITEM_TITLE, &data.tooltip, "editor.item_title")], ..Card::default() }),
            Node::Card(Card { title: self.t("editor.item_args"), controls: vec![text(ID_ITEM_ARGS, &data.args, "editor.item_args")], ..Card::default() }),
            Node::Card(Card {
                leading: leading.or(Some(Leading::Glyph(Glyph::Apps))),
                title: self.t("editor.item_icon"),
                desc: custom.map_or_else(|| self.t("editor.item_icon_default"), str::to_string),
                controls: vec![
                    Control::Button { id: ID_ITEM_ICON, label: self.t("editor.browse"), primary: false, enabled: true },
                    Control::Button { id: ID_ITEM_RESET, label: self.t("editor.item_reset"), primary: false, enabled: custom.is_some() },
                ],
                ..Card::default()
            }),
        ];
        nodes.extend(self.item_section_card(index));
        nodes
    }

    pub(super) fn item_footer(&self) -> Node {
        Node::Toolbar(vec![Control::Button { id: ID_ITEM_DONE, label: self.t("editor.done"), primary: true, enabled: true }])
    }

    /// Title / arguments typed on the item page; empty text clears the value.
    pub(super) fn on_item_text(&mut self, index: usize, id: Id, text: String) {
        let value = (!text.trim().is_empty()).then_some(text);
        if let Some(data) = self.item_mut(index) {
            match id {
                ID_ITEM_TITLE => data.tooltip = value,
                ID_ITEM_ARGS => data.args = value,
                _ => {}
            }
        }
    }
}
