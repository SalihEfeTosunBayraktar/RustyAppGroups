//! Opens the main window, editors, settings and import dialogs on demand (one instance each,
//! editors one per group) and forwards data changes to the open main window.

use std::path::PathBuf;

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{GetWindowLongPtrW, IsWindow, PostMessageW, GWLP_USERDATA};

use crate::config::{ConfigBundle, Locale};
use crate::diagnostics::note;
use crate::forms::window::{activate, open, FormParams};
use crate::forms::window_proc::{dispatch, FormCell};
use crate::forms::window_state::WM_FORMS_THEME;
use crate::editor::EditorScreen;
use crate::forms::{Event, ImportSource, Screen};
use crate::import::ImportContext;
use crate::import_dialog::ImportScreen;
use crate::group_ops::{JumpTitles, OpsContext};
use crate::import::appgroup::default_appgroup_dir;
use crate::main_window::MainScreen;
use crate::model::{Settings, Shortcut};
use crate::paths::DataPaths;
use crate::process::language;
use crate::settings_window::SettingsScreen;
use crate::shell::pinned::pinned_dir;
use crate::ui_common::theme_registry::read_inputs;

const THEME_LIGHT: &str = "Light";
const THEME_DARK: &str = "Dark";

pub struct WindowsHost {
    pub(super) cfg: ConfigBundle,
    pub(super) paths: DataPaths,
    pub(super) main: Option<HWND>,
    pub(super) settings_window: Option<HWND>,
    pub(super) editors: Vec<(Option<String>, HWND)>,
    pub(super) imports: Vec<HWND>,
    /// Windows are created but never shown (RAM probes); see `forms.hidden_env`.
    pub(super) visible: bool,
    /// Shortcut keys another program held when the resident tried to register them.
    refused_shortcuts: Vec<Shortcut>,
}

pub fn alive(hwnd: HWND) -> bool {
    // SAFETY: A stale handle fails IsWindow.
    unsafe { IsWindow(hwnd).as_bool() }
}

impl WindowsHost {
    pub fn new(cfg: ConfigBundle, paths: DataPaths) -> Self {
        let visible = std::env::var_os(&cfg.app.forms.hidden_env).is_none();
        Self { cfg, paths, main: None, settings_window: None, editors: Vec::new(), imports: Vec::new(), visible, refused_shortcuts: Vec::new() }
    }

    pub fn set_refused_shortcuts(&mut self, refused: Vec<Shortcut>) {
        self.refused_shortcuts = refused;
    }

    pub fn settings(&self) -> Settings {
        Settings::load(&self.paths.settings_file()).unwrap_or_default()
    }

    pub fn locale(&self) -> Locale {
        let code = language::resolve(&self.settings().language, &language::system_locale_name());
        self.cfg.locales.pick(code).clone()
    }

    /// App theme: Light, Dark, or the Windows apps mode for System.
    pub fn dark(&self) -> bool {
        match self.settings().app_theme.as_str() {
            THEME_LIGHT => false,
            THEME_DARK => true,
            _ => !read_inputs(&self.cfg.app.popup_view).apps_use_light.unwrap_or(true),
        }
    }

    pub fn exe() -> PathBuf {
        std::env::current_exe().unwrap_or_default()
    }

    /// Operations context touching the real taskbar pins and jump lists.
    pub fn ops(&self, locale: &Locale) -> OpsContext {
        let t = |k: &str| locale.get(k).unwrap_or(k).to_string();
        OpsContext {
            paths: self.paths.clone(),
            exe: Self::exe(),
            pinned_dir: pinned_dir(&self.cfg.app.popup_view.pinned_taskbar_dir),
            jump_titles: Some(JumpTitles { edit: t("menu.edit_group"), launch_all: t("menu.launch_all") }),
            copy_suffix: t("main.copy_suffix"),
        }
    }

    pub(super) fn open_screen(&self, screen: Box<dyn Screen>, size: [f32; 2]) -> Option<HWND> {
        let params = FormParams { screen, size, dark: self.dark(), visible: self.visible, cfg: self.cfg.clone(), paths: self.paths.clone() };
        open(params).map_err(|e| note(&format!("open window: {e}"))).ok()
    }

    pub fn show_main(&mut self) {
        if self.main.is_some_and(activate) {
            return;
        }
        let locale = self.locale();
        let screen = MainScreen::new(locale.clone(), self.cfg.app.clone(), self.ops(&locale), default_appgroup_dir());
        self.main = self.open_screen(Box::new(screen), self.cfg.app.forms.main_size);
    }

    /// One editor per group id (a new-group editor counts as `None`).
    pub fn show_editor(&mut self, group_id: Option<&str>) {
        self.editors.retain(|(_, h)| alive(*h));
        let key = group_id.map(str::to_string);
        if let Some((_, hwnd)) = self.editors.iter().find(|(k, _)| *k == key) {
            activate(*hwnd);
            return;
        }
        let locale = self.locale();
        let screen = EditorScreen::open(locale.clone(), self.cfg.app.clone(), self.ops(&locale), group_id)
            .with_section_colors(self.cfg.theme.forms_light.section_colors.clone())
            .with_refused_shortcuts(&self.refused_shortcuts);
        if let Some(hwnd) = self.open_screen(Box::new(screen), self.cfg.app.forms.editor_size) {
            self.editors.push((key, hwnd));
        }
    }

    pub fn show_settings(&mut self) {
        if self.settings_window.is_some_and(activate) {
            return;
        }
        let screen = SettingsScreen::new(self.locale(), self.cfg.app.clone(), self.paths.clone());
        self.settings_window = self.open_screen(Box::new(screen), self.cfg.app.forms.settings_size);
    }

    pub fn show_import(&mut self, source: ImportSource) {
        let ctx = ImportContext { paths: self.paths.clone(), exe: Self::exe() };
        let screen = ImportScreen::new(self.locale(), self.cfg.app.clone(), ctx, source);
        if let Some(hwnd) = self.open_screen(Box::new(screen), self.cfg.app.forms.import_size) {
            self.imports.push(hwnd);
        }
    }

    /// Lets an open main window reload after changes made elsewhere.
    pub fn notify_data_changed(&self) {
        if let Some(hwnd) = self.main.filter(|h| alive(*h)) {
            // SAFETY: USERDATA of our own form window points to its state until WM_NCDESTROY.
            let cell = unsafe { (GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const FormCell).as_ref() };
            if let Some(cell) = cell {
                dispatch(hwnd, cell, Event::DataChanged);
            }
        }
    }

    /// Recolours every open form window after the app theme changed.
    pub fn apply_theme(&mut self) {
        let dark = WPARAM(usize::from(self.dark()));
        self.any_open();
        let open = self.main.iter().chain(self.settings_window.iter()).chain(self.imports.iter()).chain(self.editors.iter().map(|(_, h)| h));
        for hwnd in open {
            // SAFETY: Posting to our own live form windows.
            unsafe {
                let _ = PostMessageW(*hwnd, WM_FORMS_THEME, dark, LPARAM(0));
            }
        }
    }

    /// Whether any form window is still open.
    pub fn any_open(&mut self) -> bool {
        self.main = self.main.filter(|h| alive(*h));
        self.settings_window = self.settings_window.filter(|h| alive(*h));
        self.editors.retain(|(_, h)| alive(*h));
        self.imports.retain(|h| alive(*h));
        self.main.is_some() || self.settings_window.is_some() || !self.editors.is_empty() || !self.imports.is_empty()
    }
}
