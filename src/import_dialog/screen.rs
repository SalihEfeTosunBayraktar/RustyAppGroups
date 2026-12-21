//! Import preview state, nodes and the import itself.

use std::path::PathBuf;

use super::plan_load::{load_plan, preview_files};
use super::*;
use crate::config::{AppConfig, Locale};
use crate::forms::{AppRequest, Card, Control, Effect, Event, Glyph, ImageKey, ImportSource, Leading, Node, Screen};
use crate::import::appgroup_settings::import_settings;
use crate::import::{apply, ImportContext, ImportOptions, ImportPlan, PlannedGroup};

pub struct ImportScreen {
    pub(super) locale: Locale,
    pub(super) app: AppConfig,
    pub(super) ctx: ImportContext,
    pub(super) source: ImportSource,
    pub(super) plan: ImportPlan,
    pub(super) selected: Vec<bool>,
    pub(super) previews: Vec<Option<String>>,
    pub(super) preview_dir: PathBuf,
    pub(super) error: Option<String>,
}

impl ImportScreen {
    pub fn new(locale: Locale, app: AppConfig, ctx: ImportContext, source: ImportSource) -> Self {
        let preview_dir = ctx.paths.root().join(&app.forms.preview_dir);
        let (plan, error) = match load_plan(&source, &ctx.paths) {
            Ok(plan) => (plan, None),
            Err(e) => (ImportPlan::default(), Some(locale.format("import.failed", &[("error", &e.to_string())]))),
        };
        let previews = preview_files(&plan, &preview_dir);
        let selected = vec![true; plan.groups.len()];
        Self { locale, app, ctx, source, plan, selected, previews, preview_dir, error }
    }

    fn t(&self, key: &str) -> String {
        self.locale.get(key).unwrap_or(key).to_string()
    }

    pub fn plan(&self) -> &ImportPlan {
        &self.plan
    }

    fn chosen(&self) -> Vec<&PlannedGroup> {
        self.plan.groups.iter().zip(&self.selected).filter(|(_, on)| **on).map(|(g, _)| g).collect()
    }

    fn desc(&self, g: &PlannedGroup) -> String {
        let mut parts = vec![self.locale.format("main.item_count", &[("n", &g.item_count.to_string())])];
        if g.exists_already {
            parts.push(self.t("import.exists"));
        }
        if !g.missing_paths.is_empty() {
            parts.push(self.locale.format("import.missing", &[("n", &g.missing_paths.len().to_string())]));
        }
        parts.join(&self.app.forms.desc_separator)
    }

    fn row(&self, i: usize, g: &PlannedGroup) -> Node {
        let leading = self.previews[i].as_deref().map_or(Leading::Glyph(Glyph::Apps), |p| Leading::Image(ImageKey::new(p, Some(p))));
        let id = ROW_BASE + i as Id;
        Node::Card(Card { id: Some(id), leading: Some(leading), title: g.name.clone(), desc: self.desc(g), controls: vec![Control::Check { id, on: self.selected[i] }], ..Card::default() })
    }

    /// Asks about missing paths first; otherwise imports right away.
    fn on_import(&mut self) -> Vec<Effect> {
        if self.chosen().iter().any(|g| !g.missing_paths.is_empty()) {
            return vec![Effect::Confirm { tag: TAG_MISSING, title: self.t("dialog.missing_title"), body: self.t("dialog.missing_paths") }];
        }
        self.import(false)
    }

    pub fn import(&mut self, drop_missing: bool) -> Vec<Effect> {
        let names: Vec<String> = self.chosen().iter().map(|g| g.name.clone()).collect();
        let mut result = apply(&self.plan, &names, ImportOptions { drop_missing }, &self.ctx).map(|_| ());
        let mut effects = vec![Effect::Request(AppRequest::DataChanged)];
        if let (Ok(()), ImportSource::AppGroup(root)) = (&result, &self.source) {
            result = import_settings(root, &self.ctx.paths).map(|_| ());
            effects.push(Effect::Request(AppRequest::SettingsChanged));
        }
        match result {
            Ok(()) => effects.push(Effect::Close),
            Err(e) => self.error = Some(self.locale.format("import.failed", &[("error", &e.to_string())])),
        }
        effects
    }

    fn select_all(&mut self, on: bool) {
        self.selected.iter_mut().for_each(|s| *s = on);
    }
}

impl Drop for ImportScreen {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.preview_dir);
    }
}

impl Screen for ImportScreen {
    fn title(&self) -> String {
        let key = match self.source {
            ImportSource::Agz(_) => "import.title_agz",
            ImportSource::TaskbarGroups(_) => "import.title_tbg",
            ImportSource::AppGroup(_) => "import.title_appgroup",
        };
        self.t(key)
    }

    fn header(&self) -> Vec<Node> {
        vec![Node::Title(self.title())]
    }

    fn body(&self) -> Vec<Node> {
        if self.plan.groups.is_empty() {
            return vec![Node::Empty { title: self.t("import.nothing"), hint: String::new() }];
        }
        let count = self.chosen().len().to_string();
        let mut nodes = vec![Node::Toolbar(vec![
            Control::Label(self.locale.format("dialog.import_preview", &[("n", &count)])),
            Control::Button { id: ID_NONE, label: self.t("import.select_none"), primary: false, enabled: true },
            Control::Button { id: ID_ALL, label: self.t("import.select_all"), primary: false, enabled: true },
        ])];
        nodes.extend(self.plan.groups.iter().enumerate().map(|(i, g)| self.row(i, g)));
        if !self.plan.rejected.is_empty() {
            nodes.push(Node::Note { text: self.locale.format("import.rejected", &[("names", &self.plan.rejected.join(", "))]), error: false });
        }
        nodes
    }

    fn footer(&self) -> Vec<Node> {
        let mut nodes: Vec<Node> = self.error.iter().map(|e| Node::Note { text: e.clone(), error: true }).collect();
        nodes.push(Node::Toolbar(vec![
            Control::Button { id: ID_CANCEL, label: self.t("editor.cancel"), primary: false, enabled: true },
            Control::Button { id: ID_IMPORT, label: self.t("import.import"), primary: true, enabled: !self.chosen().is_empty() },
        ]));
        nodes
    }

    fn handle(&mut self, event: Event) -> Vec<Effect> {
        match event {
            Event::Activate { id: ID_ALL, .. } => self.select_all(true),
            Event::Activate { id: ID_NONE, .. } => self.select_all(false),
            Event::Activate { id: ID_IMPORT, .. } => return self.on_import(),
            Event::Activate { id: ID_CANCEL, .. } | Event::Escape => return vec![Effect::Close],
            Event::Activate { id, .. } => {
                if let Some(on) = id.checked_sub(ROW_BASE).and_then(|i| self.selected.get_mut(i as usize)) {
                    *on = !*on;
                }
            }
            Event::Confirm { tag: TAG_MISSING, yes } => return self.import(yes),
            _ => {}
        }
        Vec::new()
    }
}
