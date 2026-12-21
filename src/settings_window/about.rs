//! About section: version, upstream credit (AppGroup by IanDiv, MIT) and our notices.

use std::path::PathBuf;

use super::screen::SettingsScreen;
use super::{ID_NOTICE, ID_UPSTREAM};
use crate::forms::{Card, Effect, Glyph, Leading, Node};

const VERSION: &str = env!("CARGO_PKG_VERSION");
const NOTICE: &str = include_str!("../../NOTICE.md");
const UPSTREAM_LICENSE: &str = include_str!("../../LICENSE.upstream");
const NOTICE_SEPARATOR: &str = "\n\n---\n\n";

impl SettingsScreen {
    pub(super) fn about_nodes(&self) -> Vec<Node> {
        vec![
            Node::Section(self.t("settings.section_about")),
            Node::Card(Card {
                leading: Some(Leading::Glyph(Glyph::Apps)),
                title: self.locale.format("settings.about_version", &[("version", VERSION)]),
                desc: self.t("settings.about_credit"),
                ..Card::default()
            }),
            Node::Link { id: ID_UPSTREAM, text: self.t("settings.about_upstream") },
            Node::Link { id: ID_NOTICE, text: self.t("settings.about_notice") },
        ]
    }

    /// The embedded NOTICE plus the upstream MIT license, written next to the data.
    pub fn notice_file(&self) -> std::io::Result<PathBuf> {
        let path = self.paths.root().join(&self.app.app.notice_file);
        std::fs::write(&path, format!("{NOTICE}{NOTICE_SEPARATOR}{UPSTREAM_LICENSE}"))?;
        Ok(path)
    }

    pub(super) fn on_link(&self, id: crate::forms::Id) -> Vec<Effect> {
        match id {
            ID_UPSTREAM => vec![Effect::OpenPath(self.app.app.upstream_url.clone())],
            ID_NOTICE => self.notice_file().map(|p| vec![Effect::OpenPath(p.to_string_lossy().into_owned())]).unwrap_or_default(),
            _ => Vec::new(),
        }
    }
}
