//! Builds a popup window and its state for a group: items, size, position, theme, icons.

use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

use super::items::{build_items, is_alphabetical, is_lnk, PopupItem};
use super::layout::layout;
use super::manager::{PopupManager, Slide};
use super::manager_open::OpenHow;
use super::metrics::window_size_px;
use super::search_window::windows_animations;
use super::sections::{plan, SectionPlan};
use super::spec::PopupSpec;
use super::version_info::file_description;
use super::window::{self, CreateParams};
use super::window_state::{MenuLabels, PopupWindow, Slot};
use crate::model::Group;
use crate::shell::lnk::read_lnk;
use crate::ui_common::theme::{resolve, PopupThemeMode, ResolvedTheme};
use crate::ui_common::theme_registry::read_inputs;

type Built = (Rc<RefCell<PopupWindow>>, Option<Slide>);

impl PopupManager {
    /// Fills the title and subgroup caches for `group`'s paths (exe version info, lnk descriptions).
    fn warm_caches(&mut self, group: &Group) {
        let suffix = self.shared.cfg.app.app.group_shortcut_suffix.clone();
        for path in group.path.keys() {
            if is_lnk(path) && !self.subgroups.contains_key(path) {
                let name = read_lnk(Path::new(path)).ok().and_then(|i| super::items::subgroup_name(&i.description, &suffix));
                self.subgroups.insert(path.clone(), name);
            }
            if super::items::is_exe(path) && !self.titles.contains_key(path) {
                self.titles.insert(path.clone(), file_description(path).unwrap_or_default());
            }
        }
    }

    fn items_of(&mut self, group: &Group) -> Vec<PopupItem> {
        self.warm_caches(group);
        let describe = |p: &str| self.titles.get(p).filter(|t| !t.is_empty()).cloned();
        build_items(group, describe, |p| self.subgroups.get(p).cloned().flatten())
    }

    fn theme(&self) -> (PopupThemeMode, ResolvedTheme) {
        let cfg = &self.shared.cfg;
        let mode = PopupThemeMode::parse(&self.settings.popup_theme);
        let inputs = read_inputs(&cfg.app.popup_view);
        (mode, resolve(mode, self.settings.popup_accent_background, &inputs, cfg.theme.accent_tint_opacity))
    }

    fn menu_labels(&self) -> MenuLabels {
        let lang = crate::process::language::resolve(&self.settings.language, &crate::process::language::system_locale_name());
        let l = self.shared.cfg.locales.pick(lang);
        let s = |k: &str| l.get(k).unwrap_or(k).to_string();
        MenuLabels {
            open: s("menu.open"),
            new_instance: s("menu.new_instance"),
            run_as_admin: s("menu.run_as_admin"),
            open_location: s("menu.open_location"),
            edit_group: s("menu.edit_group"),
            launch_all: self.settings.enable_launch_all.then(|| s("menu.launch_all")),
            no_match: s("popup.no_match"),
        }
    }

    fn slots(&mut self, items: Vec<PopupItem>, px: u32, token: u64) -> Vec<Slot> {
        let slots: Vec<Slot> = items
            .into_iter()
            .map(|item| {
                let key = (item.path.clone(), item.custom_icon.clone(), px);
                Slot { image: self.loader.cached(&key), key, item, arrived: None, window: None }
            })
            .collect();
        let misses: Vec<_> = slots.iter().filter(|s| s.image.is_none()).map(|s| s.key.clone()).collect();
        if let (false, Some(service)) = (misses.is_empty(), self.icon_service()) {
            self.loader.load(service, self.controller, token, misses);
        }
        slots
    }

    /// Section bands in display order; groups without sections skip the item pass.
    fn section_plan(&mut self, group: &Group) -> Option<SectionPlan> {
        if group.sections().is_empty() {
            return None;
        }
        let items = self.items_of(group);
        plan(group, &items.iter().map(|i| i.path.as_str()).collect::<Vec<_>>())
    }

    pub(super) fn build(&mut self, group: &Group, how: &OpenHow, token: u64) -> Option<Built> {
        let sections = self.section_plan(group);
        let app = &self.shared.cfg.app;
        let spec = PopupSpec { sections, ..PopupSpec::from_group(group) };
        let scale = how.geo.scale;
        let size = window_size_px(&spec, &app.popup, scale, how.geo.work.bottom - how.geo.work.top);
        let lay = layout(&spec, &app.popup, &app.popup_view, size.0 as f32 / scale, size.1 as f32 / scale);
        let (start, slide) = self.positions(how, size);
        let probe = self.probe_ms.is_some();
        let params = CreateParams { class: &app.popup_view.window_class, pos: start, size, topmost: !how.slide, probe };
        let hwnd = window::create(&params).ok()?;
        crate::trace::mark("pop.window_created");
        let (theme_mode, theme) = self.theme();
        let backdrop = window::apply_dwm(hwnd, theme.dark, theme.transparency);
        crate::trace::mark("pop.dwm_applied");
        let px = (app.popup.icon_size as f32 * scale).round() as u32;
        let (reorder, content, menu) = (!is_alphabetical(group) && spec.sections.is_none(), self.content_anim(how), self.menu_labels());
        let items = self.items_of(group);
        let slots = self.slots(items, px, token);
        crate::trace::mark("pop.slots");
        let mut w = PopupWindow::new(hwnd, token, spec, lay, slots, self.shared.clone());
        (w.scale, w.theme_mode, w.theme, w.backdrop, w.content, w.menu) = (scale, theme_mode, theme, backdrop, content, menu);
        (w.accent_setting, w.reorder_allowed) = (self.settings.popup_accent_background, reorder);
        w.preview_enabled = self.settings.enable_item_hover_preview;
        let motion = self.settings.enable_window_slide_animation || self.settings.enable_content_slide_animation;
        w.animate_field = motion && windows_animations();
        Some((Self::wrap(w), slide))
    }
}
