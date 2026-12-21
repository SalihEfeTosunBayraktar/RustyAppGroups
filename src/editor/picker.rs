//! "Add from running apps": pick apps with an open window. Classic apps are added by exe path with
//! a stored identity (window AUMID, Start menu shortcut); packaged apps via `shell:AppsFolder`.

use super::screen::EditorScreen;
use super::*;
use crate::forms::{Card, Control, Effect, Event, Glyph, ImageKey, Leading, Node};
use crate::group_ops::drop_items::{app_shortcut, resolve_all, Dropped};
use crate::group_ops::heal::HealEnv;
use crate::group_ops::start_menu::shortcut_for_exe;
use crate::model::{AppIdentity, PathData};
use crate::running::{list, RunningApp};

/// Picker page state: the apps found when it opened, the search text and the checked keys.
#[derive(Debug, Default)]
pub(super) struct PickerState {
    pub entries: Vec<RunningApp>,
    pub query: String,
    pub checked: Vec<String>,
    /// Icon source per entry: the exe, or for packaged apps their AppsFolder shortcut (the icon
    /// service reads files only; unused shortcuts are pruned at the next start).
    pub icons: Vec<String>,
}

impl PickerState {
    fn visible(&self) -> impl Iterator<Item = (usize, &RunningApp)> {
        self.entries.iter().enumerate().filter(|(_, a)| a.matches(&self.query))
    }

    fn toggle(&mut self, index: usize) {
        let Some(key) = self.entries.get(index).map(RunningApp::key) else { return };
        match self.checked.iter().position(|k| *k == key) {
            Some(pos) => drop(self.checked.remove(pos)),
            None => self.checked.push(key),
        }
    }
}

impl EditorScreen {
    /// Shows the picker with `entries` (the live list, or fixtures in tests).
    pub(super) fn open_picker(&mut self, entries: Vec<RunningApp>) -> Vec<Effect> {
        let dir = self.ctx.paths.start_shortcuts_dir();
        let icon = |a: &RunningApp| match (&a.aumid, a.packaged) {
            (Some(id), true) => app_shortcut(&dir, id, &a.title).map_or_else(|_| a.display_path(), |p| p.to_string_lossy().into_owned()),
            _ => a.exe.clone(),
        };
        let icons = entries.iter().map(icon).collect();
        self.picker = PickerState { entries, icons, ..PickerState::default() };
        self.page = Page::Picker;
        vec![Effect::Retitle]
    }

    pub(super) fn open_live_picker(&mut self) -> Vec<Effect> {
        let entries = list(&self.app.picker);
        self.open_picker(entries)
    }

    pub(super) fn picker_header(&self) -> Node {
        Node::Toolbar(vec![
            Control::Text { id: ID_PICK_SEARCH, text: self.picker.query.clone(), placeholder: self.t("picker.search"), wide: true },
            Control::IconButton { id: ID_PICK_REFRESH, glyph: Glyph::Refresh },
        ])
    }

    pub(super) fn picker_nodes(&self) -> Vec<Node> {
        if self.picker.entries.is_empty() {
            return vec![Node::Empty { title: self.t("picker.empty_title"), hint: self.t("picker.empty_hint") }];
        }
        let rows: Vec<Node> = self.picker.visible().map(|(i, app)| self.picker_row(i, app)).collect();
        if rows.is_empty() {
            return vec![Node::Empty { title: self.t("picker.no_match"), hint: String::new() }];
        }
        rows
    }

    fn picker_row(&self, index: usize, app: &RunningApp) -> Node {
        let id = PICK_BASE + index as Id;
        let path = app.display_path();
        let on = self.picker.checked.contains(&app.key());
        Node::Card(Card {
            id: Some(id),
            leading: Some(Leading::Image(ImageKey::new(self.picker.icons.get(index).unwrap_or(&path), None))),
            title: app.title.clone(),
            desc: path,
            controls: vec![Control::Check { id, on }],
            ..Card::default()
        })
    }

    pub(super) fn picker_footer(&self) -> Node {
        let n = self.picker.checked.len().to_string();
        Node::Toolbar(vec![
            Control::Button { id: ID_PICK_CANCEL, label: self.t("editor.cancel"), primary: false, enabled: true },
            Control::Button { id: ID_PICK_ADD, label: self.locale.format("picker.add", &[("n", &n)]), primary: true, enabled: n != "0" },
        ])
    }

    pub(super) fn on_picker_event(&mut self, event: Event) -> Vec<Effect> {
        match event {
            Event::Text { id: ID_PICK_SEARCH, text } => self.picker.query = text,
            Event::Activate { id: ID_PICK_CANCEL, .. } | Event::Escape => return self.close_picker(),
            Event::Activate { id: ID_PICK_REFRESH, .. } => return self.open_live_picker(),
            Event::Activate { id: ID_PICK_ADD, .. } => return self.add_picked(),
            Event::Activate { id, .. } if id >= PICK_BASE => self.picker.toggle((id - PICK_BASE) as usize),
            _ => {}
        }
        Vec::new()
    }

    fn close_picker(&mut self) -> Vec<Effect> {
        self.picker = PickerState::default();
        self.page = Page::Main;
        vec![Effect::Retitle]
    }

    /// Adds the checked apps in list order, skipping items already in the group.
    fn add_picked(&mut self) -> Vec<Effect> {
        let picked: Vec<RunningApp> = self.picker.entries.iter().filter(|a| self.picker.checked.contains(&a.key())).cloned().collect();
        let env = HealEnv::system(&self.app.heal, None);
        let mut changed = false;
        for app in &picked {
            changed |= self.add_running(app, &env);
        }
        let mut fx = self.close_picker();
        self.auto_columns();
        if changed {
            fx.extend(self.refresh_preview());
        }
        fx
    }

    fn add_running(&mut self, app: &RunningApp, env: &HealEnv) -> bool {
        let dropped = match (&app.aumid, app.packaged) {
            (Some(aumid), true) => Dropped::App { aumid: aumid.clone(), name: app.title.clone() },
            _ => Dropped::File(app.exe.clone().into()),
        };
        let paths = &self.ctx.paths;
        let Some(path) = resolve_all(&[dropped], &paths.groups_dir(), &paths.start_shortcuts_dir()).pop() else { return false };
        if self.group.path.keys().any(|k| k.eq_ignore_ascii_case(&path)) {
            return false;
        }
        let mut data = PathData::default();
        if !app.packaged {
            let lnk = shortcut_for_exe(&env.start_menus, env.scan_depth, app.exe.as_ref());
            data.set_identity(&AppIdentity { aumid: app.aumid.clone(), lnk: lnk.map(|l| l.to_string_lossy().into_owned()) });
        }
        self.group.path.insert(path, data);
        true
    }
}
