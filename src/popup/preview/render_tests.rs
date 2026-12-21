//! Offscreen renders of the preview surface (tests/out/q21_*.png); DWM thumbnails are not part of them.

use std::path::Path;

use windows::Win32::Graphics::DirectWrite::{DWriteCreateFactory, IDWriteFactory, DWRITE_FACTORY_TYPE_SHARED};

use super::layout::{thumbs, tooltip};
use super::render::{draw, measure, Body, Formats, Scene};
use crate::config::ConfigBundle;
use crate::icons::{Bgra, Wic};
use crate::shell::com::ComGuard;
use crate::ui_common::offscreen;

const SCALE: f32 = 1.5;
const NAME: &str = "Claude";
const PATH: &str = r"C:\Users\me\AppData\Local\appgroup-rs\StartAppShortcuts\Claude.lnk";

fn render(cfg: &ConfigBundle, dw: &IDWriteFactory, dark: bool, size: (f32, f32), body: Body) -> Bgra {
    let preview = &cfg.app.popup_view.preview;
    let (palette, popup) = if dark { (&cfg.theme.dark, &cfg.theme.popup_dark) } else { (&cfg.theme.light, &cfg.theme.popup_light) };
    let px = ((size.0 * SCALE).ceil() as u32, (size.1 * SCALE).ceil() as u32);
    offscreen::render(px.0, px.1, 96.0 * SCALE, |rt| {
        let res = Formats::new(dw, &cfg.theme, preview).unwrap().into_res(rt).unwrap();
        let scene = Scene { body, palette, popup, accent_tint: None, backdrop: false, cfg: preview, label_opacity: 1.0 };
        draw(rt, &res, &scene);
    })
    .unwrap()
}

fn opaque_corner(img: &Bgra) -> bool {
    img.data[3] == 0xFF
}

#[test]
fn preview_surfaces_render_opaque_in_both_themes() {
    let _com = ComGuard::new();
    let cfg = ConfigBundle::load_embedded().unwrap();
    // SAFETY: Shared DirectWrite factory creation.
    let dw: IDWriteFactory = unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED) }.unwrap();
    let preview = cfg.app.popup_view.preview.clone();
    let formats = Formats::new(&dw, &cfg.theme, &preview).unwrap();
    let (name, path) = (measure(&dw, &formats.name, NAME), measure(&dw, &formats.path, PATH));
    assert!(name.0 > 0.0 && path.0 > name.0, "text is measured");
    let tip = tooltip(name, path, &preview);
    let layout = thumbs(&[(1920.0, 1080.0), (900.0, 1200.0)], &preview);
    let titles = ["Chat - Claude".to_string(), "Settings".to_string()];
    let out = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("out");
    std::fs::create_dir_all(&out).unwrap();
    let wic = Wic::new().unwrap();
    for (dark, tag) in [(true, "dark"), (false, "light")] {
        let t = render(&cfg, &dw, dark, tip, Body::Tooltip { name: NAME, path: PATH, size: tip, name_height: name.1 });
        let b = render(&cfg, &dw, dark, (layout.width, layout.height), Body::Thumbs { layout: &layout, titles: &titles, hover: Some(1) });
        assert!(opaque_corner(&t) && opaque_corner(&b), "the preview paints the popup's opaque surface");
        assert!(!t.is_blank() && !b.is_blank());
        std::fs::write(out.join(format!("q21_tooltip_{tag}.png")), wic.encode_png(&t).unwrap()).unwrap();
        std::fs::write(out.join(format!("q21_thumbs_{tag}.png")), wic.encode_png(&b).unwrap()).unwrap();
    }
}
