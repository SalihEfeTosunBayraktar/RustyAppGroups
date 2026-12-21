use super::*;
use crate::config::ConfigBundle;

#[test]
fn version_names_the_app_and_package_version() {
    let cfg = ConfigBundle::load_embedded().unwrap();
    let text = text_for(&Command::Version, &cfg.app, &cfg.locales.en).unwrap();
    assert_eq!(text, format!("RustyAppGroups {VERSION}"));
}

#[test]
fn help_lists_every_flag_in_both_languages() {
    let cfg = ConfigBundle::load_embedded().unwrap();
    for locale in [&cfg.locales.en, &cfg.locales.tr] {
        let text = text_for(&Command::Help, &cfg.app, locale).unwrap();
        for flag in ["--silent", "LaunchAll --groupName=", "--help", "--version"] {
            assert!(text.contains(flag), "{flag} missing in {text}");
        }
        assert!(!text.contains('{'), "unfilled placeholder in {text}");
    }
}

#[test]
fn other_commands_print_nothing() {
    let cfg = ConfigBundle::load_embedded().unwrap();
    assert!(text_for(&Command::ShowMain, &cfg.app, &cfg.locales.en).is_none());
}
