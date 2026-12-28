//! Section plans, band geometry and offscreen renders (tests/out/q20_popup_*.png).

use std::path::Path;

use super::anim::ContentFrame;
use super::draw::{draw, Look, Scene};
use super::draw_cache::DrawCache;
use super::items::title_for;
use super::layout::layout;
use super::metrics::window_size_px;
use super::sections::plan;
use super::spec::PopupSpec;
use super::version_info::file_description;
use crate::config::ConfigBundle;
use crate::forms::shot_util::out_dir;
use crate::icons::{Bgra, IconService, Wic};
use crate::model::{Group, PathData, SectionStyle};
use crate::paths::DataPaths;
use crate::shell::com::ComGuard;
use crate::ui_common::offscreen;
use windows::Win32::Graphics::DirectWrite::{DWriteCreateFactory, IDWriteFactory, DWRITE_FACTORY_TYPE_SHARED};

const EXES: [&str; 8] = [
    r"C:\Windows\System32\notepad.exe",
    r"C:\Windows\explorer.exe",
    r"C:\Windows\System32\cmd.exe",
    r"C:\Windows\regedit.exe",
    r"C:\Windows\System32\Taskmgr.exe",
    r"C:\Windows\System32\control.exe",
    r"C:\Windows\System32\charmap.exe",
    r"C:\Windows\System32\mmc.exe",
];

/// Eight items: 0 and 7 without a section, 1..=3 in "Work", 4..=6 in "Tools"; "Empty" has none.
fn group(style: SectionStyle, header: bool, labels: bool) -> Group {
    let mut g = Group { group_header: header, group_col: Some(3), show_labels: Some(labels), ..Group::named("Desk") };
    EXES.iter().for_each(|p| drop(g.path.insert(p.to_string(), PathData::default())));
    let (work, tools) = (g.add_section("Work"), g.add_section("Tools"));
    g.add_section("Empty");
    g.set_section_style(style);
    for (i, data) in g.path.values_mut().enumerate() {
        data.set_section(match i { 1..=3 => Some(work), 4..=6 => Some(tools), _ => None });
    }
    g
}

fn spec_of(g: &Group) -> PopupSpec {
    let display: Vec<&str> = g.path.keys().map(String::as_str).collect();
    PopupSpec { sections: plan(g, &display), ..PopupSpec::from_group(g) }
}

#[test]
fn plan_keeps_non_empty_bands_in_order_with_the_unnamed_one_first() {
    let g = group(SectionStyle::Shelves, false, false);
    let p = spec_of(&g).sections.unwrap();
    assert_eq!(p.labels, ["", "Work", "Tools"], "empty sections are not drawn");
    assert_eq!(p.band_of, [0, 1, 1, 1, 2, 2, 2, 0]);
    assert!(!p.columns);
    assert!(plan(&Group::named("plain"), &[]).is_none());
}

#[test]
fn shelves_stack_bands_and_cells_stay_inside_their_band() {
    let cfg = ConfigBundle::load_embedded().unwrap();
    let (m, v) = (&cfg.app.popup, &cfg.app.popup_view);
    for style in [SectionStyle::Shelves, SectionStyle::Columns] {
        let s = spec_of(&group(style, true, false));
        let (w, h) = window_size_px(&s, m, 1.0, 4000);
        let l = layout(&s, m, v, w as f32, h as f32);
        let bands = &l.sections.as_ref().unwrap().bands;
        assert_eq!(bands.len(), 3);
        for (i, band) in s.sections.as_ref().unwrap().band_of.iter().enumerate() {
            let (r, c) = (bands[*band].rect, l.cells[i].button);
            assert!(c.left >= r.left && c.right <= r.right && c.top >= r.top && c.bottom <= r.bottom, "{style:?} item {i}");
        }
        let stacked = bands.windows(2).all(|b| if style == SectionStyle::Columns { b[1].rect.left > b[0].rect.right } else { b[1].rect.top > b[0].rect.bottom });
        assert!(stacked, "{style:?}");
        assert!(bands[0].label.is_none() && bands[1].label.as_ref().unwrap().1 == "Work");
        assert_eq!(l.max_scroll, 0.0, "{style:?} window fits all bands");
    }
}

#[test]
fn groups_without_sections_keep_the_plain_grid() {
    let cfg = ConfigBundle::load_embedded().unwrap();
    let (m, v) = (&cfg.app.popup, &cfg.app.popup_view);
    let mut g = group(SectionStyle::Shelves, false, false);
    for id in g.sections().iter().map(|s| s.id) {
        g.remove_section(id);
    }
    let s = spec_of(&g);
    assert_eq!(s, PopupSpec::from_group(&g));
    let (w, h) = window_size_px(&s, m, 1.0, 4000);
    assert!(layout(&s, m, v, w as f32, h as f32).sections.is_none());
}

fn render(cfg: &ConfigBundle, dw: &IDWriteFactory, service: &IconService, g: &Group, dark: bool) -> Bgra {
    let (app, theme) = (&cfg.app, &cfg.theme);
    let s = spec_of(g);
    let (w, h) = window_size_px(&s, &app.popup, 1.0, 4000);
    let l = layout(&s, &app.popup, &app.popup_view, w as f32, h as f32);
    let titles: Vec<String> = EXES.iter().map(|p| title_for(p, None, file_description)).collect();
    let icons: Vec<Bgra> = EXES.iter().map(|p| service.icon_scaled(Path::new(p), None, app.popup.icon_size).unwrap()).collect();
    let (palette, popup) = if dark { (&theme.dark, &theme.popup_dark) } else { (&theme.light, &theme.popup_light) };
    let reveal = vec![1.0; s.items];
    offscreen::render(w as u32, h as u32, 96.0, |rt| {
        let mut cache = DrawCache::new(rt, dw, theme, &app.popup_view, &s).unwrap();
        icons.iter().enumerate().for_each(|(i, b)| cache.set_icon(rt, i, b));
        let scene = Scene {
            layout: &l, title: &s.title, titles: &titles, look: Look { palette, popup, accent_tint: None, backdrop: false },
            view: &app.popup_view, hover: None, pressed: None, scroll: 0.0,
            content: ContentFrame::REST, reveal: &reveal, scale: 1.0, keys: Default::default(),
 running: &[],
 drop: None,
 field: Default::default(),
        };
        draw(rt, &cache, &scene);
    })
    .unwrap()
}

#[test]
fn screenshots_of_sectioned_popups() {
    let _com = ComGuard::new();
    let cfg = ConfigBundle::load_embedded().unwrap();
    let root = std::env::temp_dir().join(format!("appgroup-rs-sections-{}", std::process::id()));
    let service = IconService::new(cfg.app.icons.clone(), DataPaths::new(&root, cfg.app.paths.clone())).unwrap();
    // SAFETY: Shared DirectWrite factory creation.
    let dw: IDWriteFactory = unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED) }.unwrap();
    let wic = Wic::new().unwrap();
    let cases = [
        ("q20_popup_shelves_light", group(SectionStyle::Shelves, true, false), false),
        ("q20_popup_shelves_dark", group(SectionStyle::Shelves, true, false), true),
        ("q20_popup_shelves_labels_dark", group(SectionStyle::Shelves, false, true), true),
        ("q20_popup_columns_light", group(SectionStyle::Columns, true, false), false),
        ("q20_popup_columns_dark", group(SectionStyle::Columns, false, true), true),
    ];
    for (name, g, dark) in cases {
        let img = render(&cfg, &dw, &service, &g, dark);
        assert!(!img.is_blank(), "{name}");
        std::fs::write(out_dir().join(format!("{name}.png")), wic.encode_png(&img).unwrap()).unwrap();
    }
    let mut colored = group(SectionStyle::Shelves, true, false);
    let secs = colored.sections();
    colored.set_section_color(secs[0].id, Some("#5B8DEF"));
    colored.set_section_color(secs[1].id, Some("#34A87E"));
    let p = spec_of(&colored).sections.unwrap();
    assert!(p.colors[0].is_none() && p.colors[1].is_some() && p.colors[2].is_some());
    for (name, dark) in [("q27_popup_colors_light", false), ("q27_popup_colors_dark", true)] {
        let img = render(&cfg, &dw, &service, &colored, dark);
        assert!(!img.is_blank(), "{name}");
        std::fs::write(out_dir().join(format!("{name}.png")), wic.encode_png(&img).unwrap()).unwrap();
    }
    let _ = std::fs::remove_dir_all(root);
}
