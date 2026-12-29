mod app_config;
mod drop_config;
mod editor_config;
mod forms_config;
mod i18n;
mod menu_config;
mod picker_config;
mod popup_config;
mod peek_config;
mod preview_config;
mod running_config;
mod search_config;
mod section_config;
mod theme_config;
mod update_config;

#[cfg(test)]
mod config_tests;

pub use app_config::*;
pub use drop_config::DropConfig;
pub use editor_config::{Choice, EditorConfig};
pub use forms_config::{FormsConfig, FormsPalette};
pub use i18n::{Locale, Locales};
pub use menu_config::MenuView;
pub use picker_config::{HealConfig, PickerConfig};
pub use popup_config::{PopupPalette, PopupView};
pub use peek_config::PeekConfig;
pub use preview_config::PreviewConfig;
pub use running_config::RunningConfig;
pub use section_config::SectionMetrics;
pub use update_config::UpdateConfig;
pub use theme_config::{FontSizes, Palette, RgbaColor, ThemeConfig};

use std::sync::OnceLock;

use crate::AppError;

// Embedded at build time so the exe is a single file
const APP_TOML: &str = include_str!("../../config/app.toml");
const THEME_TOML: &str = include_str!("../../config/theme.toml");
const EN_TOML: &str = include_str!("../../config/locales/en.toml");
const TR_TOML: &str = include_str!("../../config/locales/tr.toml");

/// All read-only configuration in one bundle.
#[derive(Debug, Clone)]
pub struct ConfigBundle {
    pub app: AppConfig,
    pub theme: ThemeConfig,
    pub locales: Locales,
}

impl ConfigBundle {
    pub fn load_embedded() -> Result<Self, AppError> {
        Ok(Self {
            app: AppConfig::from_toml_str(APP_TOML)?,
            theme: ThemeConfig::from_toml_str(THEME_TOML)?,
            locales: Locales {
                en: Locale::from_toml_str(EN_TOML)?,
                tr: Locale::from_toml_str(TR_TOML)?,
            },
        })
    }
}

/// Embedded app config, parsed once; used for serde defaults in the model.
pub fn embedded_app() -> &'static AppConfig {
    static CELL: OnceLock<AppConfig> = OnceLock::new();
    CELL.get_or_init(|| AppConfig::from_toml_str(APP_TOML).expect("embedded app.toml is valid"))
}

/// Embedded theme config, parsed once; provides default section swatch colors.
pub fn embedded_theme() -> &'static ThemeConfig {
    static CELL: OnceLock<ThemeConfig> = OnceLock::new();
    CELL.get_or_init(|| ThemeConfig::from_toml_str(THEME_TOML).expect("embedded theme.toml is valid"))
}
