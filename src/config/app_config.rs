use serde::Deserialize;

use crate::AppError;

#[derive(Debug, Clone, Deserialize)]
pub struct AppMeta {
    pub app_name: String,
    #[serde(default)]
    pub legacy_autostart_names: Vec<String>,
    pub default_language: String,
    pub registry_run_key: String,
    pub autostart_arg: String,
    pub group_shortcut_suffix: String,
    pub group_shortcut_description: String,
    pub group_app_id: String,
    pub upstream_data_dir_name: String,
    pub upstream_url: String,
    pub import_offered_key: String,
    pub notice_file: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PathNames {
    pub data_dir_name: String,
    pub groups_dir: String,
    pub icons_dir: String,
    pub start_shortcuts_dir: String,
    pub groups_file: String,
    pub settings_file: String,
    pub icon_cache_file: String,
    pub temp_suffix: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct IpcConfig {
    pub mutex_name: String,
    pub window_class: String,
    pub copydata_id: usize,
    pub payload_separator: String,
    pub coord_separator: String,
    pub show_main_token: String,
    pub show_edit_token: String,
    pub send_timeout_ms: u32,
    pub cold_start_wait_ms: u32,
    pub cold_start_poll_ms: u32,
    /// Environment variable whose value is appended to the mutex and window class (isolated test instances).
    pub isolate_env: String,
}

impl IpcConfig {
    /// Copy whose mutex and window class carry `suffix`, so a test instance never meets the user's resident.
    pub fn with_suffix(&self, suffix: &str) -> Self {
        Self { mutex_name: format!("{}{suffix}", self.mutex_name), window_class: format!("{}{suffix}", self.window_class), ..self.clone() }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct GroupDefaults {
    pub group_col: i64,
    pub show_labels: bool,
    pub label_size: i64,
    pub label_sizes: Vec<i64>,
    pub label_position: String,
    pub header_position: String,
    pub layout: String,
    pub show_on_tray: bool,
    pub sort_mode: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SettingsDefaults {
    pub show_system_tray_icon: bool,
    pub run_at_startup: bool,
    pub check_for_updates_on_startup: bool,
    pub enable_window_slide_animation: bool,
    pub enable_content_slide_animation: bool,
    pub app_theme: String,
    pub popup_theme: String,
    pub popup_accent_background: bool,
    pub enable_launch_all: bool,
    pub language: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PopupMetrics {
    pub button_size: u32,
    pub button_size_label_bottom: u32,
    pub right_label_width: u32,
    pub right_label_height: u32,
    pub icon_size: u32,
    pub cell_margin: u32,
    pub min_cols_with_header: u32,
    pub min_width_right_labels: u32,
    pub header_height: u32,
    pub padding_x: u32,
    pub padding_y: u32,
    pub card_header_extra: u32,
    pub height_cap_margin: u32,
    pub sections: super::section_config::SectionMetrics,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PositionMetrics {
    pub spacing: u32,
    pub spacing_top: u32,
    pub spacing_autohide: u32,
    pub spacing_autohide_alt: u32,
    pub sub_popup_offset: u32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AnimationTimings {
    pub window_slide_in_ms: u32,
    pub window_slide_out_ms: u32,
    pub content_fade_ms: u32,
    pub content_translate_ms: u32,
    pub content_translate_px: u32,
    pub reopen_ignore_ms: u32,
    pub focus_grace_ms: u32,
    pub focus_poll_ms: u32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct IconConfig {
    pub png_size: u32,
    pub ico_sizes: Vec<u32>,
    pub grid2_count: usize,
    pub grid3_count: usize,
    pub grid_padding: u32,
    pub grid_cell_inset: u32,
    pub lock_timeout_ms: u32,
    pub upscale_below_px: u32,
    pub http_timeout_ms: u32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct TrayConfig {
    pub group_icon_id_base: u32,
    pub main_icon_id: u32,
    pub tooltip_max_utf16: usize,
    pub main_icon_resource_id: u16,
}

#[derive(Debug, Clone, Deserialize)]
pub struct MainWindowConfig {
    pub search_debounce_ms: u32,
    pub max_row_icons: usize,
    pub watch_ms: u32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CliConfig {
    pub edit_command: String,
    pub launch_all_command: String,
    pub silent_flag: String,
    pub help_flag: String,
    pub version_flag: String,
    pub id_option: String,
    pub group_name_option: String,
    pub group_id_option: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct LaunchConfig {
    pub open_verb: String,
    pub admin_verb: String,
    pub explorer_exe: String,
    pub select_arg: String,
    pub cancelled_code: u32,
}

/// Typed view of `config/app.toml`.
#[derive(Debug, Clone, Deserialize)]
pub struct AppConfig {
    pub app: AppMeta,
    pub paths: PathNames,
    pub ipc: IpcConfig,
    pub group_defaults: GroupDefaults,
    pub settings_defaults: SettingsDefaults,
    pub popup: PopupMetrics,
    pub popup_view: super::popup_config::PopupView,
    pub menu_view: super::menu_config::MenuView,
    pub position: PositionMetrics,
    pub animation: AnimationTimings,
    pub icons: IconConfig,
    pub tray: TrayConfig,
    pub main_window: MainWindowConfig,
    pub cli: CliConfig,
    pub launch: LaunchConfig,
    pub forms: super::forms_config::FormsConfig,
    pub editor: super::editor_config::EditorConfig,
    pub picker: super::picker_config::PickerConfig,
    pub heal: super::picker_config::HealConfig,
    pub updates: super::update_config::UpdateConfig,
}

impl AppConfig {
    pub fn from_toml_str(source: &str) -> Result<Self, AppError> {
        let parsed: Self = toml::from_str(source)
            .map_err(|err| AppError::Config(format!("failed to parse app.toml: {err}")))?;
        parsed.validate()?;
        let mut parsed = parsed;
        if let Ok(suffix) = std::env::var(&parsed.ipc.isolate_env) {
            parsed.ipc = parsed.ipc.with_suffix(&suffix);
        }
        Ok(parsed)
    }

    fn validate(&self) -> Result<(), AppError> {
        let g = &self.group_defaults;
        if !g.label_sizes.contains(&g.label_size) {
            return Err(AppError::Config("label_size must be one of label_sizes".into()));
        }
        if self.icons.ico_sizes.is_empty() || self.app.app_name.trim().is_empty() {
            return Err(AppError::Config("app_name and ico_sizes must not be empty".into()));
        }
        Ok(())
    }
}
