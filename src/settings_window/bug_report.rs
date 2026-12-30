//! The bug report card and the view that lists what is collected before the file is made.

use super::screen::SettingsScreen;
use super::{ID_REPORT, ID_REPORT_CANCEL, ID_REPORT_CREATE, ID_REPORT_NOTICE, ID_REPORT_SKIP};
use crate::diagnostics::create_report;
use crate::forms::{Card, Control, Effect, Id, Node};
use crate::AppError;

/// Cards of the view: what goes in, then what stays out.
const CONTENTS: [&str; 4] = ["app", "groups", "events", "excluded"];

impl SettingsScreen {
    fn button(&self, id: Id, key: &str, primary: bool) -> Control {
        Control::Button { id, label: self.t(key), primary, enabled: true }
    }

    fn text_card(&self, name: &str, controls: Vec<Control>) -> Node {
        Node::Card(Card { title: self.t(&format!("bug_report.{name}_title")), desc: self.t(&format!("bug_report.{name}_desc")), controls, ..Card::default() })
    }

    /// With the question skipped, a second button still shows what is collected and can turn it back on.
    pub(super) fn report_card(&self) -> Node {
        let mut controls = Vec::new();
        if self.settings.skip_bug_report_notice {
            controls.push(self.button(ID_REPORT_NOTICE, "bug_report.show_notice", false));
        }
        controls.push(self.button(ID_REPORT, "bug_report.prepare", false));
        self.text_card("card", controls)
    }

    pub(super) fn notice_nodes(&self, skip: bool) -> Vec<Node> {
        let mut nodes = vec![Node::Section(self.t("bug_report.notice_title"))];
        nodes.extend(CONTENTS.iter().map(|name| self.text_card(name, Vec::new())));
        nodes.push(self.text_card("skip", vec![Control::Toggle { id: ID_REPORT_SKIP, on: skip, enabled: true }]));
        nodes
    }

    pub(super) fn notice_footer(&self) -> Node {
        Node::Toolbar(vec![
            Control::Label(self.t("bug_report.where")),
            self.button(ID_REPORT_CANCEL, "editor.cancel", false),
            self.button(ID_REPORT_CREATE, "bug_report.create", true),
        ])
    }

    /// `None` when `id` does not belong to the bug report.
    pub(super) fn on_report(&mut self, id: Id) -> Option<Vec<Effect>> {
        let saved = self.settings.skip_bug_report_notice;
        match id {
            ID_REPORT if saved => return Some(self.make_report(true)),
            ID_REPORT | ID_REPORT_NOTICE => self.report_notice = Some(saved),
            ID_REPORT_SKIP => self.report_notice = self.report_notice.map(|skip| !skip),
            ID_REPORT_CANCEL => self.report_notice = None,
            ID_REPORT_CREATE => {
                let skip = self.report_notice.take().unwrap_or(saved);
                return Some(self.make_report(skip));
            }
            _ => return None,
        }
        Some(Vec::new())
    }

    fn make_report(&mut self, skip: bool) -> Vec<Effect> {
        let mut effects = Vec::new();
        self.error = None;
        if self.settings.skip_bug_report_notice != skip {
            self.settings.skip_bug_report_notice = skip;
            effects = self.save();
        }
        let dir = self.report_dir.clone().ok_or_else(|| AppError::Storage("the Downloads folder was not found".into()));
        match dir.and_then(|dir| create_report(&dir, &self.app.app.app_name, &self.paths, &self.settings)) {
            Ok(path) => effects.push(Effect::ShowInFolder(path)),
            Err(e) => self.error = Some(self.locale.format("main.action_failed", &[("error", &e.to_string())])),
        }
        effects
    }
}
