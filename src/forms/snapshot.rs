//! Offscreen rendering of a screen (screenshots without any window).

use super::frame::Frame;
use super::images::{BitmapCache, ImageStore};
use super::input::Interaction;
use super::render::{draw, Scene};
use super::resources::{Look, Resources};
use super::screen::Screen;
use crate::config::ConfigBundle;
use crate::icons::Bgra;
use crate::ui_common::dpi::BASE_DPI;
use crate::ui_common::offscreen;

/// What to render: the screen, the size in DIPs, theme and scale, plus a prepared interaction state.
pub struct Shot<'a> {
    pub screen: &'a dyn Screen,
    pub size: (f32, f32),
    pub dark: bool,
    pub scale: f32,
    pub inter: Interaction,
    pub store: &'a ImageStore,
}

pub fn frame_of(screen: &dyn Screen, size: (f32, f32), cfg: &ConfigBundle) -> Frame {
    Frame::build(screen.header(), screen.body(), screen.footer(), size, &cfg.app.forms)
}

/// Renders `shot` into straight-alpha pixels; COM must be initialised.
pub fn render_shot(shot: &Shot, cfg: &ConfigBundle) -> windows::core::Result<Bgra> {
    let res = Resources::new(&cfg.theme, &cfg.app.forms)?;
    let frame = frame_of(shot.screen, shot.size, cfg);
    let mut inter = shot.inter.clone();
    inter.clamp_scroll(&frame);
    let scene = Scene { frame: &frame, inter: &inter, look: Look::of(&cfg.theme, shot.dark, false), cfg: &cfg.app.forms, res: &res };
    let (w, h) = ((shot.size.0 * shot.scale).round() as u32, (shot.size.1 * shot.scale).round() as u32);
    let mut result = Ok(());
    let img = offscreen::render(w, h, BASE_DPI * shot.scale, |rt| {
        let mut bitmaps = BitmapCache::default();
        result = draw(rt, &scene, &mut bitmaps, shot.store);
    })?;
    result.map(|_| img)
}
