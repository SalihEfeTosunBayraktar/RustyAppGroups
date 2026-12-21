//! Main window state and its nodes.

use std::path::PathBuf;
use std::time::SystemTime;

use super::rows::{group_card, visible};
use super::{ID_ADD, ID_MORE, ID_RELOAD, ID_SEARCH};
use crate::config::{AppConfig, Locale};
use crate::forms::{Control, Glyph, Node, Screen};
use crate::group_ops::OpsContext;
use crate::model::GroupStore;

pub struct MainScreen {
    pub(super) locale: Locale,
    pub(super) app: AppConfig,
    pub(super) ctx: OpsContext,
    pub(super) store: GroupStore,
    /// Text in the search box; `filter` follows it after the debounce.
    pub(super) search: String,
    pub(super) filter: String,
    /// Row whose menu is open / whose delete is being confirmed (group id).
    pub(super) row_target: Option<String>,
    /// `%LOCALAPPDATA%\AppGroup`, when present (Import from AppGroup).
    pub(super) appgroup_dir: Option<PathBuf>,
    pub(super) seen_mtime: Option<SystemTime>,
}

impl MainScreen {
    pub fn new(locale: Locale, app: AppConfig, ctx: OpsContext, appgroup_dir: Option<PathBuf>) -> Self {
        let mut s = Self {
            locale, app, ctx, store: GroupStore::default(), search: String::new(), filter: String::new(),
            row_target: None, appgroup_dir, seen_mtime: None,
        };
        s.reload();
        s
    }

    pub(super) fn t(&self, key: &str) -> String {
        self.locale.get(key).unwrap_or(key).to_string()
    }

    pub(super) fn mtime(&self) -> Option<SystemTime> {
        std::fs::metadata(self.ctx.paths.groups_file()).and_then(|m| m.modified()).ok()
    }

    pub(super) fn reload(&mut self) {
        self.store = GroupStore::load(&self.ctx.paths.groups_file()).unwrap_or_default();
        self.seen_mtime = self.mtime();
    }

    pub fn store(&self) -> &GroupStore {
        &self.store
    }

    fn empty_node(&self) -> Node {
        if self.store.groups.is_empty() {
            return Node::Empty { title: self.t("main.empty_title"), hint: self.t("main.empty_hint") };
        }
        let title = self.locale.format("main.no_results", &[("q", self.filter.trim())]);
        Node::Empty { title, hint: self.t("main.no_results_hint") }
    }
}

impl Screen for MainScreen {
    fn title(&self) -> String {
        self.t("main.title")
    }

    fn header(&self) -> Vec<Node> {
        vec![
            Node::Title(self.t("main.title")),
            Node::Toolbar(vec![
                Control::Text { id: ID_SEARCH, text: self.search.clone(), placeholder: self.t("main.search"), wide: true },
                Control::IconButton { id: ID_RELOAD, glyph: Glyph::Refresh },
                Control::IconButton { id: ID_ADD, glyph: Glyph::Add },
                Control::IconButton { id: ID_MORE, glyph: Glyph::More },
            ]),
        ]
    }

    fn body(&self) -> Vec<Node> {
        let shown = visible(&self.store, &self.filter);
        if shown.is_empty() {
            return vec![self.empty_node()];
        }
        let max = self.app.main_window.max_row_icons;
        let groups: Vec<_> = self.store.groups.values().collect();
        shown.into_iter().map(|i| Node::Card(group_card(i, groups[i], &self.locale, max, true))).collect()
    }

    fn handle(&mut self, event: crate::forms::Event) -> Vec<crate::forms::Effect> {
        self.on_event(event)
    }
}
