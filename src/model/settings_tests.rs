use super::*;

#[test]
fn empty_object_yields_spec_defaults() {
    let s = Settings::default();
    assert!(s.show_system_tray_icon && s.run_at_startup && s.popup_accent_background);
    assert!(s.check_for_updates_on_startup && s.enable_window_slide_animation);
    assert!(!s.enable_launch_all);
    assert_eq!((s.app_theme.as_str(), s.popup_theme.as_str()), ("System", "WindowsMode"));
    assert_eq!(s.language, "System");
    // Shelved (Q31): both hover features are off unless the user turns them on
    assert!(!s.enable_item_hover_preview && !s.enable_taskbar_peek);
}

#[test]
fn partial_file_keeps_given_values_and_defaults_rest() {
    let s = Settings::from_json_str(r#"{"RunAtStartup":false,"PopupTheme":"Dark"}"#).unwrap();
    assert!(!s.run_at_startup);
    assert_eq!(s.popup_theme, "Dark");
    assert!(s.show_system_tray_icon);
    let on = Settings::from_json_str(r#"{"EnableTaskbarPeek":true}"#).unwrap();
    assert!(on.enable_taskbar_peek && !on.enable_item_hover_preview);
}

#[test]
fn keys_are_pascal_case_and_unknown_keys_survive() {
    let s = Settings::from_json_str(r#"{"Mystery":[1,2],"ShowSystemTrayIcon":false}"#).unwrap();
    let v: serde_json::Value = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
    assert_eq!(v["Mystery"], serde_json::json!([1, 2]));
    assert_eq!(v["ShowSystemTrayIcon"], false);
    assert!(v.get("Language").is_some());
}

#[test]
fn save_then_load_round_trips() {
    let dir = std::env::temp_dir().join(format!("appgroup-rs-settings-{}", std::process::id()));
    let file = dir.join("settings.json");
    assert_eq!(Settings::load(&file).unwrap(), Settings::default());
    let s = Settings { language: "tr".into(), ..Settings::default() };
    s.save(&file, ".tmp").unwrap();
    assert_eq!(Settings::load(&file).unwrap(), s);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn removed_grayscale_key_loads_as_an_unknown_preserved_field() {
    let s = Settings::from_json_str(r#"{"UseGrayscaleIcon":true,"RunAtStartup":false}"#).unwrap();
    assert!(!s.run_at_startup);
    assert_eq!(s.extra.get("UseGrayscaleIcon"), Some(&serde_json::json!(true)));
}
