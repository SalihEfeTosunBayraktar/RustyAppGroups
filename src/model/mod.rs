mod atomic;
mod group;
mod group_store;
mod identity;
mod recover;
mod sections;
mod settings;
mod shortcut;

#[cfg(test)]
mod group_tests;
#[cfg(test)]
mod identity_tests;
#[cfg(test)]
mod sections_tests;
#[cfg(test)]
mod settings_tests;
#[cfg(test)]
mod shortcut_tests;

pub use atomic::write_atomic;
pub use group::{Group, PathData};
pub use group_store::GroupStore;
pub use identity::{AppIdentity, IDENTITY_KEY};
pub use recover::set_aside_if_damaged;
pub use sections::{normalize_section_color, Section, SectionStyle, ITEM_SECTION_KEY, SECTIONS_KEY, SECTION_STYLE_KEY};
pub use settings::Settings;
pub use shortcut::{is_modifier_key, Shortcut, SHORTCUT_KEY};
