//! Pictures of the three menus, drawn offscreen by the real drawing code from the real row builders:
//! `cargo test menu_pictures -- --ignored` (writes tests/out/menu-*.png). MENU_LANG=en draws them in English, for the README.

use super::{picture, Entry};
use crate::config::ConfigBundle;
use crate::forms::screen::{Effect, Event, Screen};
use crate::forms::shot_util::out_dir;
use crate::group_ops::OpsContext;
use crate::icons::{Bgra, Wic};
use crate::main_window::{MainScreen, ID_MORE};
use crate::paths::DataPaths;
use crate::popup::menu::{drawn, entries};
use crate::popup::window_types::MenuLabels;
use crate::shell::com::ComGuard;
use crate::tray;

fn locale(cfg: &ConfigBundle) -> &crate::config::Locale {
    if std::env::var("MENU_LANG").as_deref() == Ok("en") { &cfg.locales.en } else { &cfg.locales.tr }
}

fn main_menu(cfg: &ConfigBundle) -> Vec<Entry> {
    let root = std::env::temp_dir().join(format!("appgroup-rs-menu-{}", std::process::id()));
    let paths = DataPaths::new(&root, cfg.app.paths.clone());
    let ctx = OpsContext { paths, exe: Default::default(), pinned_dir: None, jump_titles: None, copy_suffix: String::new() };
    let mut screen = MainScreen::new(locale(cfg).clone(), cfg.app.clone(), ctx, Some(root.clone()));
    let effects = screen.handle(Event::Activate { id: ID_MORE, option: 0 });
    let _ = std::fs::remove_dir_all(root);
    match effects.into_iter().next() {
        Some(Effect::Menu { items, .. }) => items,
        other => panic!("no menu: {other:?}"),
    }
}

fn popup_menu(cfg: &ConfigBundle) -> Vec<Entry> {
    let s = |k: &str| locale(cfg).format(k, &[]);
    let labels = MenuLabels {
        open: s("menu.open"),
        new_instance: s("menu.new_instance"),
        run_as_admin: s("menu.run_as_admin"),
        open_location: s("menu.open_location"),
        edit_group: s("menu.edit_group"),
        launch_all: Some(s("menu.launch_all")),
        no_match: String::new(),
    };
    drawn(&entries(&labels, true))
}

#[test]
#[ignore = "writes pictures into tests/out"]
fn menu_pictures() {
    let _com = ComGuard::new();
    let cfg = ConfigBundle::load_embedded().unwrap();
    let tray = tray::menu_entries(&tray::main_items(locale(&cfg)));
    let menus = [("main", main_menu(&cfg)), ("popup", popup_menu(&cfg)), ("tray", tray)];
    let wic = Wic::new().unwrap();
    let save = |name: String, image: &Bgra| std::fs::write(out_dir().join(format!("{name}.png")), wic.encode_png(image).unwrap()).unwrap();
    for (dark, theme) in [(true, "dark"), (false, "light")] {
        for scale in [1.0f32, 1.5] {
            let shots: Vec<Bgra> = menus.iter().map(|(_, rows)| picture(&cfg, rows, Some(0), dark, scale).unwrap()).collect();
            for ((name, _), shot) in menus.iter().zip(&shots) {
                save(format!("menu-{name}-{theme}-{}", (scale * 100.0) as u32), shot);
            }
            // Side by side on the app's own surface, to look at them together
            let surface = if dark { cfg.theme.dark.surface } else { cfg.theme.light.surface };
            let (width, height) = (shots.iter().map(|s| s.width).sum(), shots.iter().map(|s| s.height).max().unwrap());
            let byte = |v: f32| (v * 255.0).round() as u8;
            let pixel = [byte(surface.b), byte(surface.g), byte(surface.r), 255];
            let mut sheet = Bgra::from_raw(width, height, pixel.repeat((width * height) as usize)).unwrap();
            let mut x = 0;
            for shot in &shots {
                sheet.blend(shot, x, 0);
                x += shot.width;
            }
            save(format!("menu-sheet-{theme}-{}", (scale * 100.0) as u32), &sheet);
        }
    }
}
