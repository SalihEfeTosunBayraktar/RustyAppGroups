//! Nodes of the editor's main page.

use std::path::Path;

use super::screen::EditorScreen;
use super::*;
use crate::forms::{Card, Control, Glyph, ImageKey, Leading, Node};
use crate::group_ops::IconChoice;
use crate::popup::items::{is_alphabetical, title_for};
use crate::popup::version_info::file_description;

impl EditorScreen {
    pub(super) fn main_nodes(&self) -> Vec<Node> {
        let mut nodes = vec![self.name_card()];
        if self.renamed() {
            nodes.push(Node::Note { text: self.t("dialog.rename_warning"), error: false });
        }
        nodes.push(self.icon_card());
        nodes.extend(self.item_nodes_list());
        nodes.extend(self.customize_nodes());
        nodes
    }

    pub(super) fn main_footer(&self) -> Node {
        Node::Toolbar(vec![
            Control::Button { id: ID_CANCEL, label: self.t("editor.cancel"), primary: false, enabled: true },
            Control::Button { id: ID_SAVE, label: self.t("editor.save"), primary: true, enabled: true },
        ])
    }

    /// An existing group whose name was changed (the taskbar pin is lost on rename).
    pub(super) fn renamed(&self) -> bool {
        let name = self.group.group_name.trim();
        self.original_name.as_deref().is_some_and(|o| !name.is_empty() && o != name)
    }

    fn name_card(&self) -> Node {
        let name = Control::Text { id: ID_NAME, text: self.group.group_name.clone(), placeholder: self.t("editor.name"), wide: true };
        Node::Card(Card { title: self.t("editor.name"), controls: vec![name], ..Card::default() })
    }

    /// Segment index of the icon kind: 0 = regular file, then one per grid edge.
    pub(super) fn icon_kind(&self) -> usize {
        match &self.icon {
            IconChoice::Grid(n) => self.app.editor.grid_edges.iter().position(|e| e == n).map_or(0, |p| p + 1),
            _ => 0,
        }
    }

    fn icon_preview(&self) -> (Leading, String) {
        let apps = Leading::Glyph(Glyph::Apps);
        match &self.icon {
            IconChoice::Image(p) => {
                let text = p.to_string_lossy();
                let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                (Leading::Image(ImageKey::new(&text, Some(&text))), name)
            }
            IconChoice::Grid(_) if IconChoice::from_group_icon(&self.original_icon) == self.icon && Path::new(&self.original_icon).is_file() => {
                (Leading::Image(ImageKey::new(&self.original_icon, Some(&self.original_icon))), self.t("editor.icon_grid_hint"))
            }
            IconChoice::Grid(_) => (apps, self.t("editor.icon_grid_hint")),
            IconChoice::None => (apps, self.t("editor.icon_none")),
        }
    }

    fn icon_card(&self) -> Node {
        let labels = ["editor.icon_regular", "editor.icon_grid2", "editor.icon_grid3"].iter().map(|k| self.t(k)).collect();
        let mut controls = vec![Control::Segmented { id: ID_ICON_KIND, labels, selected: Some(self.icon_kind()), enabled: true }];
        if self.icon_kind() == 0 {
            controls.insert(0, Control::Button { id: ID_ICON_BROWSE, label: self.t("editor.browse"), primary: false, enabled: true });
        }
        let (leading, desc) = self.icon_preview();
        Node::Card(Card { leading: Some(leading), title: self.t("editor.icon"), desc, controls, ..Card::default() })
    }

    fn item_nodes_list(&self) -> Vec<Node> {
        let count = self.group.path.len().to_string();
        let mut nodes = vec![
            Node::Section(self.locale.format("editor.items", &[("n", &count)])),
            Node::Toolbar(vec![Control::Button { id: ID_ADD, label: self.t("editor.add_item"), primary: false, enabled: true }]),
        ];
        if self.group.path.is_empty() {
            nodes.push(Node::Note { text: self.t("editor.items_empty"), error: false });
        }
        let reorder = !is_alphabetical(&self.group);
        nodes.extend(self.group.path.iter().enumerate().map(|(i, (path, data))| {
            Node::Card(Card {
                id: Some(item_id(i, ITEM_EDIT)),
                leading: Some(Leading::Image(ImageKey::new(path, data.icon.as_deref()))),
                title: title_for(path, data.tooltip.as_deref(), file_description),
                desc: path.clone(),
                controls: vec![
                    Control::IconButton { id: item_id(i, ITEM_EDIT), glyph: Glyph::Edit },
                    Control::IconButton { id: item_id(i, ITEM_REMOVE), glyph: Glyph::Close },
                ],
                reorder: reorder.then_some((LIST_ITEMS, i)),
                ..Card::default()
            })
        }));
        nodes
    }
}
