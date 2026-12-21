//! Per-window state of a form: screen, interaction, render target, images.

use std::sync::mpsc::Receiver;
use std::sync::Arc;

use windows::Win32::Foundation::{D2DERR_RECREATE_TARGET, HWND, RECT};
use windows::Win32::Graphics::Direct2D::Common::{D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_PIXEL_FORMAT, D2D_SIZE_U};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1Factory, ID2D1HwndRenderTarget, ID2D1RenderTarget, D2D1_FACTORY_TYPE_SINGLE_THREADED,
    D2D1_HWND_RENDER_TARGET_PROPERTIES, D2D1_PRESENT_OPTIONS_NONE, D2D1_RENDER_TARGET_PROPERTIES,
    D2D1_RENDER_TARGET_TYPE_DEFAULT, D2D1_RENDER_TARGET_TYPE_SOFTWARE, D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::GetClientRect;

use super::frame::Frame;
use super::images::{image_keys, BitmapCache, ImageStore};
use super::input::Interaction;
use super::render::{draw, Scene};
use super::resources::{Look, Resources};
use super::screen::Screen;
use crate::config::ConfigBundle;
use crate::group_ops::drop_items::Dropped;
use crate::icons::IconService;
use crate::paths::DataPaths;
use crate::ui_common::dpi::BASE_DPI;

/// Posted when background icons arrived; posted when a drop delivered items.
pub const WM_FORMS_IMAGE: u32 = windows::Win32::UI::WindowsAndMessaging::WM_APP + 0x61;
pub const WM_FORMS_DROP: u32 = windows::Win32::UI::WindowsAndMessaging::WM_APP + 0x62;
/// Posted when the app theme changed; `wparam` is 1 for dark.
pub const WM_FORMS_THEME: u32 = windows::Win32::UI::WindowsAndMessaging::WM_APP + 0x63;

pub struct FormWindow {
    pub hwnd: HWND,
    pub cfg: ConfigBundle,
    pub screen: Box<dyn Screen>,
    pub inter: Interaction,
    pub dark: bool,
    pub mica: bool,
    pub drops: Option<Receiver<Vec<Dropped>>>,
    pub tracking_leave: bool,
    res: Resources,
    d2d: ID2D1Factory,
    target: Option<ID2D1HwndRenderTarget>,
    bitmaps: BitmapCache,
    store: ImageStore,
    paths: DataPaths,
    icons: Option<Arc<IconService>>,
}

impl FormWindow {
    pub fn new(hwnd: HWND, cfg: ConfigBundle, screen: Box<dyn Screen>, paths: DataPaths, dark: bool) -> windows::core::Result<Self> {
        let res = Resources::new(&cfg.theme, &cfg.app.forms)?;
        // SAFETY: Creates a single-threaded factory owned by this window.
        let d2d: ID2D1Factory = unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)? };
        let store = ImageStore::new(cfg.app.forms.image_cache_max);
        Ok(Self {
            hwnd, cfg, screen, inter: Interaction::default(), dark, mica: false, drops: None, tracking_leave: false,
            res, d2d, target: None, bitmaps: BitmapCache::default(), store, paths, icons: None,
        })
    }

    pub fn scale(&self) -> f32 {
        // SAFETY: Our own window.
        let dpi = unsafe { GetDpiForWindow(self.hwnd) };
        if dpi == 0 { 1.0 } else { dpi as f32 / BASE_DPI }
    }

    fn client_px(&self) -> (u32, u32) {
        let mut rc = RECT::default();
        // SAFETY: Our own window.
        unsafe {
            let _ = GetClientRect(self.hwnd, &mut rc);
        }
        ((rc.right - rc.left).max(1) as u32, (rc.bottom - rc.top).max(1) as u32)
    }

    pub fn frame(&self) -> Frame {
        let (w, h) = self.client_px();
        let scale = self.scale();
        Frame::build(self.screen.header(), self.screen.body(), self.screen.footer(), (w as f32 / scale, h as f32 / scale), &self.cfg.app.forms)
    }

    /// Converts client pixels to DIPs.
    pub fn dip(&self, x: i32, y: i32) -> (f32, f32) {
        let s = self.scale();
        (x as f32 / s, y as f32 / s)
    }

    pub fn on_resize(&mut self) {
        let (w, h) = self.client_px();
        if let Some(t) = &self.target {
            // SAFETY: Live target.
            if unsafe { t.Resize(&D2D_SIZE_U { width: w, height: h }) }.is_err() {
                self.drop_target();
            }
        }
    }

    pub fn drop_target(&mut self) {
        self.target = None;
        self.bitmaps.clear();
    }

    fn ensure_target(&mut self) -> windows::core::Result<ID2D1HwndRenderTarget> {
        if let Some(t) = &self.target {
            return Ok(t.clone());
        }
        let (w, h) = self.client_px();
        let dpi = BASE_DPI * self.scale();
        let kind = if self.cfg.app.forms.software_render { D2D1_RENDER_TARGET_TYPE_SOFTWARE } else { D2D1_RENDER_TARGET_TYPE_DEFAULT };
        let props = D2D1_RENDER_TARGET_PROPERTIES {
            r#type: kind,
            pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
            dpiX: dpi,
            dpiY: dpi,
            ..Default::default()
        };
        let hwnd_props = D2D1_HWND_RENDER_TARGET_PROPERTIES { hwnd: self.hwnd, pixelSize: D2D_SIZE_U { width: w, height: h }, presentOptions: D2D1_PRESENT_OPTIONS_NONE };
        // SAFETY: Valid factory and our own window.
        let rt = unsafe { self.d2d.CreateHwndRenderTarget(&props, &hwnd_props)? };
        // SAFETY: Live target; grayscale text avoids ClearType fringes over Mica.
        unsafe { rt.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE) };
        self.target = Some(rt.clone());
        Ok(rt)
    }

    pub fn paint(&mut self) {
        let Ok(rt) = self.ensure_target() else { return };
        let frame = self.frame();
        self.inter.clamp_scroll(&frame);
        self.request_images(&frame);
        let scene = Scene { frame: &frame, inter: &self.inter, look: Look::of(&self.cfg.theme, self.dark, self.mica), cfg: &self.cfg.app.forms, res: &self.res };
        let base: &ID2D1RenderTarget = &rt;
        // SAFETY: BeginDraw/EndDraw pair on a live target.
        let result = unsafe {
            rt.BeginDraw();
            let _ = draw(base, &scene, &mut self.bitmaps, &self.store);
            rt.EndDraw(None, None)
        };
        if matches!(&result, Err(e) if e.code() == D2DERR_RECREATE_TARGET) {
            self.drop_target();
        }
    }

    fn request_images(&mut self, frame: &Frame) {
        let mut keys = image_keys(&frame.header.nodes);
        keys.extend(image_keys(&frame.body.nodes));
        if keys.iter().all(|k| self.store.get(k).is_some()) {
            return;
        }
        if self.icons.is_none() {
            self.icons = IconService::new(self.cfg.app.icons.clone(), self.paths.clone()).ok().map(Arc::new);
        }
        let px = (self.cfg.app.forms.leading_size * self.scale()).round() as u32;
        if let Some(service) = &self.icons {
            self.store.request(keys, service, px, self.hwnd, WM_FORMS_IMAGE);
        }
    }

    /// Images arrived on the loader thread; returns whether a repaint is needed.
    pub fn on_images(&mut self) -> bool {
        self.store.drain()
    }

    /// DPI changed: images and the target are rebuilt at the new scale.
    pub fn on_dpi(&mut self) {
        self.store.clear();
        self.drop_target();
    }

    pub fn reload_images(&mut self) {
        self.store.clear();
        self.bitmaps.clear();
    }
}
