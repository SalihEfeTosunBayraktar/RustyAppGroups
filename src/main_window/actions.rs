//! Main window event handling.

use super::screen::MainScreen;
use super::*;
use crate::menu;
use crate::backup::export_backup;
use crate::forms::{AppRequest, Effect, Event, FileFilter, ImportSource};
use crate::group_ops::store_ops::{delete_group, duplicate_group, reorder_groups};
use crate::group_ops::taskbar::force_update;
use crate::model::Settings;
use crate::AppError;

const LNK_EXT: &str = "lnk";

impl MainScreen {
    pub(super) fn on_event(&mut self, event: Event) -> Vec<Effect> {
        match event {
            Event::Opened => self.on_opened(),
            Event::Text { id: ID_SEARCH, text } => {
                self.search = text;
                vec![Effect::Timer { id: TIMER_SEARCH, ms: self.app.main_window.search_debounce_ms }]
            }
            Event::Timer(TIMER_SEARCH) => {
                self.filter = self.search.clone();
                Vec::new()
            }
            Event::Timer(TIMER_WATCH) => self.on_watch(),
            Event::Activate { id, .. } => self.on_activate(id),
            Event::Menu { tag: TAG_MORE, pick } => self.on_more(pick),
            Event::Menu { tag: TAG_ROW, pick } => self.on_row_menu(pick),
            Event::Confirm { tag: TAG_DELETE, yes: true } => self.on_delete(),
            Event::Confirm { tag: TAG_OFFER, yes } => self.on_offer(yes),
            Event::Files { tag, mut paths } if !paths.is_empty() => {
                let path = paths.swap_remove(0);
                let source = if tag == TAG_AGZ { ImportSource::Agz(path) } else { ImportSource::TaskbarGroups(path) };
                vec![Effect::Request(AppRequest::OpenImport(source))]
            }
            Event::SaveTo { tag: TAG_EXPORT, path } => self.result(export_backup(&self.ctx.paths, &path).map(|_| ())),
            Event::Reorder { list: LIST_GROUPS, from, to } if self.filter.trim().is_empty() => self.changed(reorder_groups(&self.ctx, from, to).map(|_| ())),
            Event::DragOut { list: LIST_GROUPS, index } => self.drag_out(index),
            Event::DataChanged => {
                self.reload();
                vec![Effect::ReloadImages]
            }
            _ => Vec::new(),
        }
    }

    fn watch_timer(&self) -> Effect {
        Effect::Timer { id: TIMER_WATCH, ms: self.app.main_window.watch_ms }
    }

    fn on_opened(&mut self) -> Vec<Effect> {
        let mut effects = vec![self.watch_timer()];
        if self.should_offer_import() {
            effects.push(Effect::Confirm { tag: TAG_OFFER, title: self.t("main.offer_title"), body: self.t("main.offer_body") });
        }
        effects
    }

    /// File watcher: reloads when `appgroups.json` changed on disk.
    fn on_watch(&mut self) -> Vec<Effect> {
        let mut effects = Vec::new();
        if self.mtime() != self.seen_mtime {
            self.reload();
            effects.push(Effect::ReloadImages);
        }
        effects.push(self.watch_timer());
        effects
    }

    fn group_id_at(&self, index: usize) -> Option<String> {
        self.store.groups.get_index(index).map(|(k, _)| k.clone())
    }

    fn on_activate(&mut self, id: Id) -> Vec<Effect> {
        match id {
            ID_RELOAD => {
                self.reload();
                vec![Effect::ReloadImages]
            }
            ID_RELEASE => vec![Effect::OpenPath(self.app.updates.release_url.clone())],
            ID_ADD => vec![Effect::Request(AppRequest::OpenEditor(None))],
            ID_MORE => vec![Effect::Menu { tag: TAG_MORE, anchor: ID_MORE, items: self.entries(MORE_ITEMS.iter().map(|&(_, k, i, s)| (k, i, s))) }],
            _ => self.on_row(id),
        }
    }

    fn on_row(&mut self, id: Id) -> Vec<Effect> {
        let Some((index, part)) = row_of(id) else { return Vec::new() };
        let Some(group_id) = self.group_id_at(index) else { return Vec::new() };
        match part {
            ROW_EDIT | ROW_CARD => vec![Effect::Request(AppRequest::OpenEditor(Some(group_id)))],
            ROW_MENU => {
                self.row_target = Some(group_id);
                vec![Effect::Menu { tag: TAG_ROW, anchor: id, items: self.entries(ROW_ITEMS.into_iter()) }]
            }
            _ => Vec::new(),
        }
    }

    /// Menu rows of `(text key, icon, separator above)`.
    fn entries(&self, rows: impl Iterator<Item = (&'static str, &'static str, bool)>) -> Vec<menu::Entry> {
        rows.flat_map(|(key, icon, above)| above.then_some(None).into_iter().chain([menu::item(self.t(key), icon)])).collect()
    }

    fn agz_filter(&self) -> FileFilter {
        FileFilter { label: self.t("main.agz_filter"), patterns: self.app.editor.backup_patterns.clone() }
    }

    fn on_more(&mut self, pick: usize) -> Vec<Effect> {
        let Some((item, ..)) = MORE_ITEMS.get(pick) else { return Vec::new() };
        match item {
            MoreItem::ImportAgz => vec![Effect::OpenFiles { tag: TAG_AGZ, filter: self.agz_filter(), multi: false, folders: false }],
            MoreItem::ImportTbg => vec![Effect::OpenFiles { tag: TAG_TBG, filter: self.agz_filter(), multi: false, folders: true }],
            MoreItem::ImportAppGroup => match self.appgroup_dir.clone().filter(|d| d.is_dir()) {
                Some(dir) => vec![Effect::Request(AppRequest::OpenImport(ImportSource::AppGroup(dir)))],
                None => vec![Effect::Message { title: self.t("main.title"), body: self.t("main.appgroup_missing") }],
            },
            MoreItem::Export => vec![Effect::SaveFile { tag: TAG_EXPORT, filter: self.agz_filter(), name: self.t("main.backup_name") }],
            MoreItem::ForceTaskbarUpdate => {
                force_update(&self.ctx, &self.store);
                Vec::new()
            }
            MoreItem::Settings => vec![Effect::Request(AppRequest::OpenSettings)],
        }
    }

    fn on_row_menu(&mut self, pick: usize) -> Vec<Effect> {
        let Some(id) = self.row_target.clone() else { return Vec::new() };
        let Some(name) = self.store.groups.get(&id).map(|g| g.group_name.clone()) else { return Vec::new() };
        match pick {
            ROW_OPEN_LOCATION => vec![Effect::OpenPath(self.ctx.paths.groups_dir().join(&name).to_string_lossy().into_owned())],
            ROW_DUPLICATE => self.changed(duplicate_group(&self.ctx, &id).map(|_| ())),
            ROW_DELETE => {
                let body = self.locale.format("dialog.confirm_delete_body", &[("name", &name)]);
                vec![Effect::Confirm { tag: TAG_DELETE, title: self.t("dialog.confirm_delete_title"), body }]
            }
            _ => Vec::new(),
        }
    }

    fn on_delete(&mut self) -> Vec<Effect> {
        let Some(id) = self.row_target.take() else { return Vec::new() };
        self.changed(delete_group(&self.ctx, &id).map(|_| ()))
    }

    fn drag_out(&self, index: usize) -> Vec<Effect> {
        let Some((_, group)) = self.store.groups.get_index(index) else { return Vec::new() };
        let name = &group.group_name;
        let lnk = self.ctx.paths.groups_dir().join(name).join(format!("{name}.{LNK_EXT}"));
        if lnk.is_file() { vec![Effect::DragOut(lnk)] } else { Vec::new() }
    }

    /// After a data change: reload, drop cached icons, tell the resident (tray, popup), report errors.
    fn changed(&mut self, result: Result<(), AppError>) -> Vec<Effect> {
        self.reload();
        let mut effects = self.result(result);
        effects.push(Effect::ReloadImages);
        effects.push(Effect::Request(AppRequest::DataChanged));
        effects
    }

    fn result(&self, result: Result<(), AppError>) -> Vec<Effect> {
        match result {
            Ok(()) => Vec::new(),
            Err(e) => vec![Effect::Message { title: self.t("main.title"), body: self.locale.format("main.action_failed", &[("error", &e.to_string())]) }],
        }
    }

    fn settings(&self) -> Settings {
        Settings::load(&self.ctx.paths.settings_file()).unwrap_or_default()
    }

    fn should_offer_import(&self) -> bool {
        let offered = self.settings().extra.get(&self.app.app.import_offered_key).and_then(|v| v.as_bool()).unwrap_or(false);
        !offered && self.store.groups.is_empty() && self.appgroup_dir.as_ref().is_some_and(|d| d.is_dir())
    }

    fn on_offer(&mut self, yes: bool) -> Vec<Effect> {
        let mut settings = self.settings();
        settings.extra.insert(self.app.app.import_offered_key.clone(), serde_json::Value::Bool(true));
        let _ = settings.save(&self.ctx.paths.settings_file(), self.ctx.paths.temp_suffix());
        match (yes, self.appgroup_dir.clone()) {
            (true, Some(dir)) => vec![Effect::Request(AppRequest::OpenImport(ImportSource::AppGroup(dir)))],
            _ => Vec::new(),
        }
    }
}
