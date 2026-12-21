//! Editor state, loading and the `Screen` implementation.

use super::Page;
use crate::config::{AppConfig, Locale};
use crate::forms::{Effect, Event, Node, Screen};
use crate::group_ops::{IconChoice, OpsContext};
use crate::model::{Group, GroupStore};

pub struct EditorScreen {
    pub(super) locale: Locale,
    pub(super) app: AppConfig,
    pub(super) ctx: OpsContext,
    /// Store key of the edited group; `None` for a new group.
    pub(super) id: Option<String>,
    pub(super) original_name: Option<String>,
    /// `groupIcon` as loaded, shown as the preview while the icon kind is unchanged.
    pub(super) original_icon: String,
    pub(super) group: Group,
    pub(super) icon: IconChoice,
    pub(super) columns_text: String,
    /// New groups follow the item count until the columns are typed in.
    pub(super) columns_auto: bool,
    pub(super) page: Page,
    pub(super) error: Option<String>,
}

impl EditorScreen {
    /// Opens `group_id` looked up fresh (ids are renumbered on reorder); unknown or `None` = new group.
    pub fn open(locale: Locale, app: AppConfig, ctx: OpsContext, group_id: Option<&str>) -> Self {
        let store = GroupStore::load(&ctx.paths.groups_file()).unwrap_or_default();
        let found = group_id.and_then(|id| store.groups.get(id).map(|g| (id.to_string(), g.clone())));
        let (id, group) = match found {
            Some((id, g)) => (Some(id), g),
            None => (None, Group::named("")),
        };
        let columns_auto = id.is_none();
        let columns_text = if columns_auto { String::new() } else { group.columns().to_string() };
        Self {
            original_name: id.as_ref().map(|_| group.group_name.clone()),
            original_icon: group.group_icon.clone(),
            icon: IconChoice::from_group_icon(&group.group_icon),
            locale, app, ctx, id, group, columns_text, columns_auto, page: Page::Main, error: None,
        }
    }

    pub(super) fn t(&self, key: &str) -> String {
        self.locale.get(key).unwrap_or(key).to_string()
    }

    pub fn group(&self) -> &Group {
        &self.group
    }

    pub fn is_new(&self) -> bool {
        self.id.is_none()
    }

    /// Default columns of upstream: 3 when there are more than 3 items, else the item count.
    pub(super) fn auto_columns(&mut self) {
        if self.columns_auto {
            let n = self.group.path.len() as i64;
            let default = self.app.group_defaults.group_col;
            let cols = if n > default { default } else { n.max(1) };
            self.group.group_col = Some(cols);
            self.columns_text = cols.to_string();
        }
    }
}

impl Screen for EditorScreen {
    fn title(&self) -> String {
        match (self.page, self.id.is_some()) {
            (Page::Item(_), _) => self.t("editor.item_edit_title"),
            (_, true) => self.t("editor.title_edit"),
            _ => self.t("editor.title_new"),
        }
    }

    fn header(&self) -> Vec<Node> {
        vec![Node::Title(self.title())]
    }

    fn body(&self) -> Vec<Node> {
        match self.page {
            Page::Main => self.main_nodes(),
            Page::Item(i) => self.item_nodes(i),
        }
    }

    fn footer(&self) -> Vec<Node> {
        let mut nodes: Vec<Node> = self.error.iter().map(|e| Node::Note { text: e.clone(), error: true }).collect();
        nodes.push(match self.page {
            Page::Main => self.main_footer(),
            Page::Item(_) => self.item_footer(),
        });
        nodes
    }

    fn handle(&mut self, event: Event) -> Vec<Effect> {
        self.on_event(event)
    }

    fn accepts_drop(&self) -> bool {
        self.page == Page::Main
    }
}
