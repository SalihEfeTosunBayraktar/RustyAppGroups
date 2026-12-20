use super::*;

#[test]
fn embedded_bundle_loads() {
    let bundle = ConfigBundle::load_embedded().unwrap();
    assert_eq!(bundle.app.app.app_name, "appgroup-rs");
    assert_eq!(bundle.app.popup.button_size, 40);
    assert_eq!(bundle.app.animation.window_slide_in_ms, 200);
    assert_eq!(bundle.app.icons.ico_sizes, vec![256, 128, 64, 32, 16]);
}

#[test]
fn hex_colors_parse_with_and_without_alpha() {
    let c = RgbaColor::from_hex("#FF000080").unwrap();
    assert_eq!((c.r, c.g, c.b), (1.0, 0.0, 0.0));
    assert!((c.a - 128.0 / 255.0).abs() < 1e-6);
    assert_eq!(RgbaColor::from_hex("00FF00").unwrap().a, 1.0);
    assert!(RgbaColor::from_hex("#12345").is_err());
    assert!(RgbaColor::from_hex("#GG0000").is_err());
}

#[test]
fn theme_resolves_both_palettes() {
    let bundle = ConfigBundle::load_embedded().unwrap();
    assert!(bundle.theme.dark.surface.r < bundle.theme.light.surface.r);
}

#[test]
fn locales_have_identical_key_sets() {
    let l = ConfigBundle::load_embedded().unwrap().locales;
    let en: Vec<_> = l.en.keys().collect();
    let tr: Vec<_> = l.tr.keys().collect();
    assert_eq!(en, tr);
    assert!(en.len() > 80);
}

#[test]
fn locale_format_substitutes_and_falls_back_to_key() {
    let l = ConfigBundle::load_embedded().unwrap().locales;
    assert_eq!(l.en.format("main.more_items", &[("n", "3")]), "+3");
    assert_eq!(l.pick("tr").get("tray.exit"), Some("Çıkış"));
    assert_eq!(l.pick("xx").get("tray.exit"), Some("Exit"));
    assert_eq!(l.en.format("no.such.key", &[]), "no.such.key");
}
