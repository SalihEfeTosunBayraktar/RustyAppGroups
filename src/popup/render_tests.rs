//! Offscreen screenshots of the popup through the real draw code (tests/out/popup_*.png).

use std::path::{Path, PathBuf};

use super::anim::ContentFrame;
use super::draw::{draw, Hit, Look, Scene};
use super::draw_cache::DrawCache;
use super::items::title_for;
use super::layout::layout;
use super::metrics::window_size_px;
use super::spec::{HeaderPos, LabelMode, PopupSpec};
use super::version_info::file_description;
use crate::config::{ConfigBundle, RgbaColor};
use crate::icons::{Bgra, IconService, Wic};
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
/// The last slot is left without an icon on purpose: it shows the loading placeholder.
const LOADING_SLOTS: usize = 1;
const ACCENT: RgbaColor = RgbaColor { r: 0.0, g: 0.2, b: 0.45, a: 1.0 };

#[derive(Clone, Copy)]
enum Variant {
    Light,
    Dark,
    Accent,
}

struct Case {
    name: &'static str,
    spec: PopupSpec,
    scale: f32,
    variant: Variant,
}

fn spec(items: usize, columns: u32, header: Option<HeaderPos>, card: bool, labels: LabelMode) -> PopupSpec {
    PopupSpec { title: "Development".into(), items, columns, header, card, labels, label_size: 12.0, sections: None }
}

fn out_dir() -> PathBuf {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("out");
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn render_case(cfg: &ConfigBundle, dw: &IDWriteFactory, service: &IconService, case: &Case) -> Bgra {
    let (app, theme) = (&cfg.app, &cfg.theme);
    let (w, h) = window_size_px(&case.spec, &app.popup, case.scale, 4000);
    let l = layout(&case.spec, &app.popup, &app.popup_view, w as f32 / case.scale, h as f32 / case.scale);
    let titles: Vec<String> = EXES.iter().cycle().take(case.spec.items).map(|p| title_for(p, None, file_description)).collect();
    let px = (app.popup.icon_size as f32 * case.scale).round() as u32;
    let icons: Vec<Bgra> = EXES.iter().cycle().take(case.spec.items).map(|p| service.icon_scaled(Path::new(p), None, px).unwrap()).collect();
    let dark = !matches!(case.variant, Variant::Light);
    let (palette, popup) = if dark { (&theme.dark, &theme.popup_dark) } else { (&theme.light, &theme.popup_light) };
    let accent_tint = matches!(case.variant, Variant::Accent).then_some(RgbaColor { a: theme.accent_tint_opacity, ..ACCENT });
    let reveal = vec![1.0; case.spec.items];
    offscreen::render(w as u32, h as u32, 96.0 * case.scale, |rt| {
        let mut cache = DrawCache::new(rt, dw, theme, &app.popup_view, &case.spec).unwrap();
        icons.iter().enumerate().take(case.spec.items.saturating_sub(LOADING_SLOTS)).for_each(|(i, b)| cache.set_icon(rt, i, b));
        let scene = Scene {
            layout: &l,
            title: &case.spec.title,
            titles: &titles,
            look: Look { palette, popup, accent_tint, backdrop: false },
            view: &app.popup_view,
            hover: Some(Hit::Cell(1)),
            pressed: None,
            scroll: 0.0,
            content: ContentFrame::REST,
            reveal: &reveal,
            scale: case.scale, keys: Default::default(),
 running: &[],
 drop: None,
 field: Default::default(),
        };
        draw(rt, &cache, &scene);
    })
    .unwrap()
}

fn cases() -> Vec<Case> {
    use LabelMode::{Bottom, Right};
    const NO: LabelMode = LabelMode::None;
    let c = |name, spec, scale, variant| Case { name, spec, scale, variant };
    vec![
        c("popup_default_3col", spec(7, 3, None, false, NO), 1.0, Variant::Dark),
        c("popup_labels_bottom", spec(7, 3, None, false, Bottom), 1.0, Variant::Dark),
        c("popup_labels_right", spec(5, 1, None, false, Right), 1.0, Variant::Dark),
        c("popup_header_top_card", spec(7, 3, Some(HeaderPos::Top), true, NO), 1.0, Variant::Dark),
        c("popup_header_bottom", spec(7, 3, Some(HeaderPos::Bottom), false, NO), 1.0, Variant::Dark),
        c("popup_light", spec(7, 3, Some(HeaderPos::Top), true, Bottom), 1.0, Variant::Light),
        c("popup_dark", spec(7, 3, Some(HeaderPos::Top), true, Bottom), 1.0, Variant::Dark),
        c("popup_accent", spec(7, 3, Some(HeaderPos::Top), false, NO), 1.0, Variant::Accent),
        c("popup_dpi125", spec(7, 3, Some(HeaderPos::Top), true, Bottom), 1.25, Variant::Dark),
        c("popup_dpi150", spec(7, 3, Some(HeaderPos::Top), true, Bottom), 1.5, Variant::Light),
        c("popup_header_bottom_card", spec(7, 3, Some(HeaderPos::Bottom), true, Bottom), 1.0, Variant::Dark),
        c("popup_labels_right_header", spec(5, 1, Some(HeaderPos::Top), true, Right), 1.0, Variant::Light),
        c("popup_accent_labels", spec(7, 3, Some(HeaderPos::Bottom), false, Bottom), 1.25, Variant::Accent),
        c("popup_one_column", spec(3, 1, Some(HeaderPos::Top), false, NO), 1.0, Variant::Dark),
    ]
}

fn render_bg(cfg: &ConfigBundle, dw: &IDWriteFactory, dark: bool, backdrop: bool, accent: bool) -> Bgra {
    let (app, theme) = (&cfg.app, &cfg.theme);
    let s = spec(3, 3, Some(HeaderPos::Bottom), true, LabelMode::None);
    let (w, h) = window_size_px(&s, &app.popup, 1.0, 4000);
    let l = layout(&s, &app.popup, &app.popup_view, w as f32, h as f32);
    let (palette, popup) = if dark { (&theme.dark, &theme.popup_dark) } else { (&theme.light, &theme.popup_light) };
    let accent_tint = accent.then_some(RgbaColor { a: theme.accent_tint_opacity, ..ACCENT });
    offscreen::render(w as u32, h as u32, 96.0, |rt| {
        let cache = DrawCache::new(rt, dw, theme, &app.popup_view, &s).unwrap();
        let scene = Scene {
            layout: &l, title: &s.title, titles: &[], look: Look { palette, popup, accent_tint, backdrop },
            view: &app.popup_view, hover: None, pressed: None, scroll: 0.0,
            content: ContentFrame::REST, reveal: &[], scale: 1.0, keys: Default::default(),
 running: &[],
 drop: None,
 field: Default::default(),
        };
        draw(rt, &cache, &scene);
    })
    .unwrap()
}

fn px_rgba(img: &Bgra, x: u32, y: u32) -> [u8; 4] {
    let i = ((y * img.width + x) * 4) as usize;
    [img.data[i + 2], img.data[i + 1], img.data[i], img.data[i + 3]]
}

#[test]
fn background_surface_matches_transparency_and_accent() {
    let _com = ComGuard::new();
    let cfg = ConfigBundle::load_embedded().unwrap();
    // SAFETY: Shared DirectWrite factory creation.
    let dw: IDWriteFactory = unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED) }.unwrap();
    let dark_solid = render_bg(&cfg, &dw, true, false, false);
    let (hx, hy) = (dark_solid.width - 2, dark_solid.height - 2);
    assert_eq!(px_rgba(&dark_solid, hx, hy), [0x20, 0x20, 0x20, 0xFF], "dark header opaque #202020");
    assert_eq!(px_rgba(&dark_solid, 2, 2), [0x2B, 0x2B, 0x2B, 0xFF], "dark card #202020 + #FFFFFF0D");
    let light_solid = render_bg(&cfg, &dw, false, false, false);
    assert_eq!(px_rgba(&light_solid, hx, hy), [0xF3, 0xF3, 0xF3, 0xFF], "light header opaque #F3F3F3");
    let dark_acrylic = render_bg(&cfg, &dw, true, true, false);
    assert_eq!(px_rgba(&dark_acrylic, hx, hy), [0x20, 0x20, 0x20, 0xBF], "dark acrylic tint keeps alpha");
    let accent_acrylic = render_bg(&cfg, &dw, true, true, true);
    assert_eq!(px_rgba(&accent_acrylic, hx, hy)[3], 0xCC, "accent over acrylic stays translucent");
    let accent_solid = render_bg(&cfg, &dw, true, false, true);
    assert_eq!(px_rgba(&accent_solid, hx, hy)[3], 0xFF, "accent without backdrop is opaque");
}

#[test]
fn popup_screenshots_match_window_size() {
    let _com = ComGuard::new();
    let cfg = ConfigBundle::load_embedded().unwrap();
    let root = std::env::temp_dir().join(format!("appgroup-rs-render-{}", std::process::id()));
    let service = IconService::new(cfg.app.icons.clone(), DataPaths::new(&root, cfg.app.paths.clone())).unwrap();
    // SAFETY: Shared DirectWrite factory creation.
    let dw: IDWriteFactory = unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED) }.unwrap();
    let wic = Wic::new().unwrap();
    for case in cases() {
        let img = render_case(&cfg, &dw, &service, &case);
        let (w, h) = window_size_px(&case.spec, &cfg.app.popup, case.scale, 4000);
        assert_eq!((img.width, img.height), (w as u32, h as u32), "{}", case.name);
        assert!(!img.is_blank(), "{}", case.name);
        std::fs::write(out_dir().join(format!("{}.png", case.name)), wic.encode_png(&img).unwrap()).unwrap();
    }
    let _ = std::fs::remove_dir_all(root);
}
