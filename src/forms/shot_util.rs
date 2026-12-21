//! Test helpers: offscreen screenshots of screens into `tests/out/<name>.png`.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::frame::Frame;
use super::images::{image_keys, ImageStore};
use super::input::Interaction;
use super::screen::Screen;
use super::snapshot::{render_shot, Shot};
use crate::config::ConfigBundle;
use crate::icons::{IconService, Wic};
use crate::paths::DataPaths;

pub fn out_dir() -> PathBuf {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("out");
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Loads every image the screen shows, synchronously, at `scale`.
pub fn images_for(screen: &dyn Screen, cfg: &ConfigBundle, paths: &DataPaths, scale: f32) -> ImageStore {
    let service = IconService::new(cfg.app.icons.clone(), paths.clone()).unwrap();
    let px = (cfg.app.forms.leading_size * scale).round() as u32;
    let mut store = ImageStore::new(cfg.app.forms.image_cache_max);
    let mut keys = image_keys(&screen.header());
    keys.extend(image_keys(&screen.body()));
    for key in keys {
        let custom = key.custom.as_ref().map(PathBuf::from);
        let img = service.icon_scaled(Path::new(&key.path), custom.as_deref(), px).ok().map(Arc::new);
        store.insert(key, img);
    }
    store
}

pub struct ShotSpec<'a> {
    pub name: &'a str,
    pub size: (f32, f32),
    pub dark: bool,
    pub scale: f32,
    pub inter: Interaction,
}

/// Renders and writes `tests/out/<name>.png`; returns the frame for further checks.
pub fn save_shot(screen: &dyn Screen, spec: ShotSpec, store: &ImageStore, cfg: &ConfigBundle) -> Frame {
    let shot = Shot { screen, size: spec.size, dark: spec.dark, scale: spec.scale, inter: spec.inter, store };
    let img = render_shot(&shot, cfg).unwrap();
    let wic = Wic::new().unwrap();
    std::fs::write(out_dir().join(format!("{}.png", spec.name)), wic.encode_png(&img).unwrap()).unwrap();
    super::snapshot::frame_of(screen, spec.size, cfg)
}
