//! About section: version, upstream credit (AppGroup by IanDiv, MIT) and our notices.

use std::path::PathBuf;

use super::screen::SettingsScreen;
use super::{ID_NOTICE, ID_RELEASE, ID_UPSTREAM};
use crate::forms::{Card, Effect, Glyph, Leading, Node};

const VERSION: &str = env!("CARGO_PKG_VERSION");
const NOTICE: &str = include_str!("../../NOTICE.md");
const UPSTREAM_LICENSE: &str = include_str!("../../LICENSE.upstream");
const NOTICE_SEPARATOR: &str = "\n\n---\n\n";

impl SettingsScreen {
    pub(super) fn about_nodes(&self) -> Vec<Node> {
        let mut nodes = vec![
            Node::Section(self.t("settings.section_about")),
            Node::Card(Card {
                leading: Some(Leading::Glyph(Glyph::Apps)),
                title: self.locale.format("settings.about_version", &[("version", VERSION)]),
                desc: self.t("settings.about_credit"),
                ..Card::default()
            }),
            self.report_card(),
            Node::Link { id: ID_UPSTREAM, text: self.t("settings.about_upstream") },
            Node::Link { id: ID_NOTICE, text: self.t("settings.about_notice") },
        ];
        let on = self.settings.notify_new_version;
        if let Some(version) = crate::update::available(on, &self.paths, &self.app.updates, VERSION) {
            let text = self.locale.format("update.available", &[("version", &version)]);
            nodes.insert(2, Node::Link { id: ID_RELEASE, text: format!("{text} · {}", self.t("update.open")) });
        }
        nodes
    }

    /// The embedded NOTICE plus the upstream MIT license, written next to the data.
    pub fn notice_file(&self) -> std::io::Result<PathBuf> {
        let path = self.paths.root().join(&self.app.app.notice_file);
        std::fs::write(&path, format!("{NOTICE}{NOTICE_SEPARATOR}{UPSTREAM_LICENSE}"))?;
        Ok(path)
    }

    pub(super) fn on_link(&self, id: crate::forms::Id) -> Vec<Effect> {
        match id {
            ID_RELEASE => vec![Effect::OpenPath(self.app.updates.release_url.clone())],
            ID_UPSTREAM => vec![Effect::OpenPath(self.app.app.upstream_url.clone())],
            ID_NOTICE => self.notice_file().map(|p| vec![Effect::OpenPath(p.to_string_lossy().into_owned())]).unwrap_or_default(),
            _ => Vec::new(),
        }
    }
}
