//! Settings state, nodes and immediate save.

use std::path::PathBuf;

use super::*;
use crate::config::{AppConfig, Choice, EditorConfig, Locale};
use crate::forms::{AppRequest, Card, Control, Effect, Event, Node, Screen};
use crate::model::Settings;
use crate::paths::DataPaths;

pub struct SettingsScreen {
    pub(super) locale: Locale,
    pub(super) app: AppConfig,
    pub(super) paths: DataPaths,
    pub(super) settings: Settings,
    pub(super) error: Option<String>,
    /// The view listing what a bug report collects is open; holds its "don't ask again" switch.
    pub(super) report_notice: Option<bool>,
    pub(super) report_dir: Option<PathBuf>,
}

impl SettingsScreen {
    pub fn new(locale: Locale, app: AppConfig, paths: DataPaths) -> Self {
        let settings = Settings::load(&paths.settings_file()).unwrap_or_default();
        Self { locale, app, paths, settings, error: None, report_notice: None, report_dir: crate::diagnostics::downloads_dir() }
    }

    pub(super) fn t(&self, key: &str) -> String {
        self.locale.get(key).unwrap_or(key).to_string()
    }

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    fn toggle(&self, key: &str, id: Id, on: bool) -> Node {
        Node::Card(Card { title: self.t(key), controls: vec![Control::Toggle { id, on, enabled: true }], ..Card::default() })
    }

    fn choice(&self, key: &str, desc: String, id: Id, choices: &[Choice], value: &str) -> Node {
        let labels = choices.iter().map(|c| self.t(&c.label)).collect();
        let control = Control::Segmented { id, labels, selected: Some(EditorConfig::index_of(choices, value)), enabled: true };
        Node::Card(Card { title: self.t(key), desc, controls: vec![control], ..Card::default() })
    }

    fn general_nodes(&self) -> Vec<Node> {
        let (s, e) = (&self.settings, &self.app.editor);
        vec![
            Node::Section(self.t("settings.section_general")),
            self.toggle("settings.run_at_startup", ID_STARTUP, s.run_at_startup),
            self.toggle("settings.tray_icon", ID_TRAY, s.show_system_tray_icon),
            self.choice("settings.language", self.t("settings.language_note"), ID_LANGUAGE, &e.languages, &s.language),
            self.choice("settings.app_theme", String::new(), ID_APP_THEME, &e.app_themes, &s.app_theme),
            Node::Card(Card {
                title: self.t("settings.notify_version"),
                desc: self.t("settings.notify_version_note"),
                controls: vec![Control::Toggle { id: ID_NOTIFY_VERSION, on: s.notify_new_version, enabled: true }],
                ..Card::default()
            }),
        ]
    }

    fn popup_nodes(&self) -> Vec<Node> {
        let (s, e) = (&self.settings, &self.app.editor);
        vec![
            Node::Section(self.t("settings.section_popup")),
            self.choice("settings.popup_theme", String::new(), ID_POPUP_THEME, &e.popup_themes, &s.popup_theme),
            self.toggle("settings.popup_accent", ID_ACCENT, s.popup_accent_background),
            self.toggle("settings.window_animation", ID_WINDOW_ANIM, s.enable_window_slide_animation),
            self.toggle("settings.content_animation", ID_CONTENT_ANIM, s.enable_content_slide_animation),
            self.toggle("settings.launch_all", ID_LAUNCH_ALL, s.enable_launch_all),
            self.toggle("settings.item_hover_preview", ID_HOVER_PREVIEW, s.enable_item_hover_preview),
            self.toggle("settings.taskbar_peek", ID_TASKBAR_PEEK, s.enable_taskbar_peek),
        ]
    }

    /// Applies a control; `false` when `id` is not a setting.
    fn apply(&mut self, id: Id, option: usize) -> bool {
        let e = self.app.editor.clone();
        let pick = |choices: &[Choice], current: &str| choices.get(option).map_or_else(|| current.to_string(), |c| c.value.clone());
        let s = &mut self.settings;
        match id {
            ID_STARTUP => s.run_at_startup = !s.run_at_startup,
            ID_TRAY => s.show_system_tray_icon = !s.show_system_tray_icon,
            ID_LANGUAGE => s.language = pick(&e.languages, &s.language),
            ID_APP_THEME => s.app_theme = pick(&e.app_themes, &s.app_theme),
            ID_POPUP_THEME => s.popup_theme = pick(&e.popup_themes, &s.popup_theme),
            ID_ACCENT => s.popup_accent_background = !s.popup_accent_background,
            ID_WINDOW_ANIM => s.enable_window_slide_animation = !s.enable_window_slide_animation,
            ID_CONTENT_ANIM => s.enable_content_slide_animation = !s.enable_content_slide_animation,
            ID_LAUNCH_ALL => s.enable_launch_all = !s.enable_launch_all,
            ID_HOVER_PREVIEW => s.enable_item_hover_preview = !s.enable_item_hover_preview,
            ID_TASKBAR_PEEK => s.enable_taskbar_peek = !s.enable_taskbar_peek,
            ID_NOTIFY_VERSION => s.notify_new_version = !s.notify_new_version,
            _ => return false,
        }
        true
    }

    /// Saves right away and tells the resident (tray, autostart, popup).
    pub(super) fn save(&mut self) -> Vec<Effect> {
        match self.settings.save(&self.paths.settings_file(), self.paths.temp_suffix()) {
            Ok(()) => {
                self.error = None;
                vec![Effect::Request(AppRequest::SettingsChanged)]
            }
            Err(e) => {
                self.error = Some(self.locale.format("main.action_failed", &[("error", &e.to_string())]));
                Vec::new()
            }
        }
    }
}

impl Screen for SettingsScreen {
    fn title(&self) -> String {
        self.t("settings.title")
    }

    fn header(&self) -> Vec<Node> {
        vec![Node::Title(self.title())]
    }

    fn body(&self) -> Vec<Node> {
        if let Some(skip) = self.report_notice {
            return self.notice_nodes(skip);
        }
        let mut nodes = self.general_nodes();
        nodes.extend(self.popup_nodes());
        nodes.extend(self.about_nodes());
        nodes
    }

    fn footer(&self) -> Vec<Node> {
        let error = self.error.iter().map(|e| Node::Note { text: e.clone(), error: true });
        error.chain(self.report_notice.map(|_| self.notice_footer())).collect()
    }

    fn handle(&mut self, event: Event) -> Vec<Effect> {
        match event {
            Event::Activate { id, option } if self.apply(id, option) => self.save(),
            Event::Activate { id, .. } => self.on_report(id).unwrap_or_else(|| self.on_link(id)),
            Event::Escape if self.report_notice.take().is_some() => Vec::new(),
            Event::Escape => vec![Effect::Close],
            _ => Vec::new(),
        }
    }
}
