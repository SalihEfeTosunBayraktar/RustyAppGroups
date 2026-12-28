//! README images of sectioned popups (shelves and columns), rendered offscreen with fixed English demo data.
//! Run explicitly: `cargo test readme_section_images -- --ignored` (writes docs/screenshots/sections-*.png).

use std::path::Path;

use super::anim::ContentFrame;
use super::draw::{draw, Look, Scene};
use super::draw_cache::DrawCache;
use super::items::title_for;
use super::layout::layout;
use super::metrics::window_size_px;
use super::sections::plan;
use super::spec::{HeaderPos, LabelMode, PopupSpec};
use super::version_info::file_description;
use crate::config::ConfigBundle;
use crate::icons::{Bgra, IconService, Wic};
use crate::model::{Group, PathData, SectionStyle};
use crate::paths::DataPaths;
use crate::shell::com::ComGuard;
use crate::ui_common::offscreen;
use windows::Win32::Graphics::DirectWrite::{DWriteCreateFactory, IDWriteFactory, DWRITE_FACTORY_TYPE_SHARED};

/// (executable, English title, section index).
const ITEMS: [(&str, &str, usize); 6] = [
    (r"C:\Windows\System32\notepad.exe", "Notepad", 0),
    (r"C:\Windows\explorer.exe", "Explorer", 0),
    (r"C:\Windows\System32\cmd.exe", "Console", 0),
    (r"C:\Windows\regedit.exe", "Regedit", 1),
    (r"C:\Windows\System32\Taskmgr.exe", "Tasks", 1),
    (r"C:\Windows\System32\charmap.exe", "Charmap", 1),
];

fn group(style: SectionStyle) -> Group {
    let mut g = Group { group_header: true, group_col: Some(3), show_labels: Some(true), ..Group::named("Workspace") };
    ITEMS.iter().for_each(|(p, _, _)| drop(g.path.insert(p.to_string(), PathData::default())));
    let ids = [g.add_section("Apps"), g.add_section("Tools")];
    g.set_section_style(style);
    for (data, (_, _, s)) in g.path.values_mut().zip(ITEMS) {
        data.set_section(Some(ids[s]));
    }
    g
}

fn render(cfg: &ConfigBundle, dw: &IDWriteFactory, service: &IconService, style: SectionStyle, dark: bool) -> Bgra {
    let (app, theme) = (&cfg.app, &cfg.theme);
    let g = group(style);
    let display: Vec<&str> = g.path.keys().map(String::as_str).collect();
    let spec = PopupSpec { sections: plan(&g, &display), ..PopupSpec::from_group(&g) };
    let scale = 2.0;
    let (w, h) = window_size_px(&spec, &app.popup, scale, 4000);
    let l = layout(&spec, &app.popup, &app.popup_view, w as f32 / scale, h as f32 / scale);
    let titles: Vec<String> = ITEMS.iter().map(|(_, t, _)| t.to_string()).collect();
    let px = (app.popup.icon_size as f32 * scale).round() as u32;
    let icons: Vec<Bgra> = ITEMS.iter().map(|(p, _, _)| service.icon_scaled(Path::new(p), None, px).unwrap()).collect();
    let (palette, popup) = if dark { (&theme.dark, &theme.popup_dark) } else { (&theme.light, &theme.popup_light) };
    let reveal = vec![1.0; spec.items];
    offscreen::render(w as u32, h as u32, 96.0 * scale, |rt| {
        let mut cache = DrawCache::new(rt, dw, theme, &app.popup_view, &spec).unwrap();
        icons.iter().enumerate().for_each(|(i, b)| cache.set_icon(rt, i, b));
        let scene = Scene {
            layout: &l, title: &spec.title, titles: &titles, look: Look { palette, popup, accent_tint: None, backdrop: false },
            view: &app.popup_view, hover: None, pressed: None, scroll: 0.0,
            content: ContentFrame::REST, reveal: &reveal, scale, keys: Default::default(),
 running: &[],
 drop: None,
 field: Default::default(),
        };
        draw(rt, &cache, &scene);
    })
    .unwrap()
}

#[test]
#[ignore = "writes README images into docs/screenshots"]
fn readme_section_images() {
    let _com = ComGuard::new();
    let cfg = ConfigBundle::load_embedded().unwrap();
    let root = std::env::temp_dir().join(format!("appgroup-rs-readme-{}", std::process::id()));
    let service = IconService::new(cfg.app.icons.clone(), DataPaths::new(&root, cfg.app.paths.clone())).unwrap();
    // SAFETY: Shared DirectWrite factory creation.
    let dw: IDWriteFactory = unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED) }.unwrap();
    let wic = Wic::new().unwrap();
    let out = Path::new(env!("CARGO_MANIFEST_DIR")).join("docs").join("screenshots");
    let cases = [("sections-shelves", SectionStyle::Shelves, false), ("sections-columns", SectionStyle::Columns, false),
        ("sections-shelves-dark", SectionStyle::Shelves, true), ("sections-columns-dark", SectionStyle::Columns, true)];
    for (name, style, dark) in cases {
        let img = render(&cfg, &dw, &service, style, dark);
        assert!(!img.is_blank(), "{name}");
        std::fs::write(out.join(format!("{name}.png")), wic.encode_png(&img).unwrap()).unwrap();
    }
    let _ = std::fs::remove_dir_all(root);
}

const DEMO_EXES: [&str; 7] = [
    r"C:\Windows\System32\notepad.exe",
    r"C:\Windows\explorer.exe",
    r"C:\Windows\System32\cmd.exe",
    r"C:\Windows\regedit.exe",
    r"C:\Windows\System32\Taskmgr.exe",
    r"C:\Windows\System32\control.exe",
    r"C:\Windows\System32\charmap.exe",
];

/// The plain "Development" popup (header, card, bottom labels) at 2x, the input of scripts/readme_taskbar.py.
fn render_demo(cfg: &ConfigBundle, dw: &IDWriteFactory, service: &IconService, dark: bool) -> Bgra {
    let (app, theme) = (&cfg.app, &cfg.theme);
    let spec = PopupSpec { title: "Development".into(), items: 7, columns: 3, header: Some(HeaderPos::Top), card: true, labels: LabelMode::Bottom, label_size: 12.0, sections: None };
    let scale = 2.0;
    let (w, h) = window_size_px(&spec, &app.popup, scale, 4000);
    let l = layout(&spec, &app.popup, &app.popup_view, w as f32 / scale, h as f32 / scale);
    let titles: Vec<String> = DEMO_EXES.iter().map(|p| title_for(p, None, file_description)).collect();
    let px = (app.popup.icon_size as f32 * scale).round() as u32;
    let icons: Vec<Bgra> = DEMO_EXES.iter().map(|p| service.icon_scaled(Path::new(p), None, px).unwrap()).collect();
    let (palette, popup) = if dark { (&theme.dark, &theme.popup_dark) } else { (&theme.light, &theme.popup_light) };
    let reveal = vec![1.0; spec.items];
    offscreen::render(w as u32, h as u32, 96.0 * scale, |rt| {
        let mut cache = DrawCache::new(rt, dw, theme, &app.popup_view, &spec).unwrap();
        icons.iter().enumerate().for_each(|(i, b)| cache.set_icon(rt, i, b));
        let scene = Scene {
            layout: &l, title: &spec.title, titles: &titles, look: Look { palette, popup, accent_tint: None, backdrop: false },
            view: &app.popup_view, hover: None, pressed: None, scroll: 0.0,
            content: ContentFrame::REST, reveal: &reveal, scale, keys: Default::default(),
 running: &[],
 drop: None,
 field: Default::default(),
        };
        draw(rt, &cache, &scene);
    })
    .unwrap()
}

#[test]
#[ignore = "writes the popup renders used by scripts/readme_taskbar.py into tests/out"]
fn readme_popup_for_taskbar_mockup() {
    let _com = ComGuard::new();
    let cfg = ConfigBundle::load_embedded().unwrap();
    let root = std::env::temp_dir().join(format!("appgroup-rs-readme-demo-{}", std::process::id()));
    let service = IconService::new(cfg.app.icons.clone(), DataPaths::new(&root, cfg.app.paths.clone())).unwrap();
    // SAFETY: Shared DirectWrite factory creation.
    let dw: IDWriteFactory = unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED) }.unwrap();
    let wic = Wic::new().unwrap();
    let out = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("out");
    std::fs::create_dir_all(&out).unwrap();
    for (name, dark) in [("readme_popup_light", false), ("readme_popup_dark", true)] {
        let img = render_demo(&cfg, &dw, &service, dark);
        assert!(!img.is_blank(), "{name}");
        std::fs::write(out.join(format!("{name}.png")), wic.encode_png(&img).unwrap()).unwrap();
    }
    let _ = std::fs::remove_dir_all(root);
}
