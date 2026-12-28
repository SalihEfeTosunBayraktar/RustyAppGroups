//! State of one open popup window and its Direct2D rendering.

use std::rc::Rc;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::Instant;

use windows::Win32::Foundation::{D2DERR_RECREATE_TARGET, HWND, RECT};
use windows::Win32::Graphics::Direct2D::Common::{D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_PIXEL_FORMAT, D2D_SIZE_U};
use windows::Win32::Graphics::Direct2D::{
    ID2D1Factory, ID2D1HwndRenderTarget, ID2D1RenderTarget, D2D1_HWND_RENDER_TARGET_PROPERTIES, D2D1_PRESENT_OPTIONS_IMMEDIATELY,
    D2D1_RENDER_TARGET_PROPERTIES, D2D1_RENDER_TARGET_TYPE_DEFAULT, D2D1_RENDER_TARGET_TYPE_SOFTWARE,
    D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE,
};
use windows::Win32::Graphics::DirectWrite::IDWriteFactory;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::UI::WindowsAndMessaging::GetClientRect;

use super::anim::{fade_out, reveal, ContentAnim, ContentFrame};
use super::draw::{draw, Hit, KeyView, Look, Scene};
use super::draw_cache::DrawCache;
use super::drop::DropState;
use super::field::Field;
use super::items::PopupItem;
use super::layout::PopupLayout;
use super::loader::IconKey;
use super::search::Search;
use super::search_window::Grow;
use super::spec::PopupSpec;
pub use super::window_types::{Drag, Handled, MenuLabels};
use crate::config::ConfigBundle;
use crate::icons::Bgra;
use crate::ui_common::dpi::BASE_DPI;
use crate::ui_common::theme::{PopupThemeMode, ResolvedTheme};

/// Device-independent resources shared by every popup.
pub struct Shared {
    pub cfg: ConfigBundle,
    pub d2d: ID2D1Factory,
    pub dwrite: IDWriteFactory,
}

pub struct Slot {
    pub item: PopupItem,
    pub key: IconKey,
    pub image: Option<Arc<Bgra>>,
    pub arrived: Option<Instant>,
    /// The most recently used open window of this item (Q45).
    pub window: Option<isize>,
}

pub struct PopupWindow {
    pub hwnd: HWND,
    pub token: u64,
    pub spec: PopupSpec,
    pub layout: PopupLayout,
    pub slots: Vec<Slot>,
    pub scale: f32,
    pub theme_mode: PopupThemeMode,
    pub accent_setting: bool,
    pub theme: ResolvedTheme,
    pub backdrop: bool,
    pub content: Option<ContentAnim>,
    pub shown_at: Option<Instant>,
    /// Content fade-out while a peek closes: (start, duration ms).
    pub fade_out: Option<(Instant, u32)>,
    pub hover: Option<Hit>,
    pub pressed: Option<Hit>,
    pub scroll: f32,
    pub search: Search,
    pub field: Field,
    /// False with animations off: the search field switches at once.
    pub animate_field: bool,
    pub(super) caret_on: bool,
    pub(super) grown: Option<Grow>,
    pub drag: Option<Drag>,
    /// Files being dragged over the popup (Q46).
    pub dropping: Option<DropState>,
    pub tracking_leave: bool,
    pub reorder_allowed: bool,
    /// `EnableItemHoverPreview`: off arms no hover delay timer at all.
    pub preview_enabled: bool,
    pub menu_open: bool,
    pub menu: MenuLabels,
    pub cancel: Arc<AtomicBool>,
    pub shared: Rc<Shared>,
    target: Option<ID2D1HwndRenderTarget>,
    cache: Option<DrawCache>,
}

impl PopupWindow {
    pub fn new(hwnd: HWND, token: u64, spec: PopupSpec, layout: PopupLayout, slots: Vec<Slot>, shared: Rc<Shared>) -> Self {
        Self {
            hwnd, token, spec, layout, slots, shared,
            scale: 1.0, theme_mode: PopupThemeMode::WindowsMode, accent_setting: false,
            theme: ResolvedTheme { dark: true, accent_tint: None, transparency: false }, backdrop: false, content: None, shown_at: None, fade_out: None,
            hover: None, pressed: None, scroll: 0.0, search: Search::default(), field: Field::default(), animate_field: true, caret_on: false, grown: None, drag: None, dropping: None, tracking_leave: false, reorder_allowed: false, preview_enabled: false,
            menu_open: false, menu: MenuLabels::default(), cancel: Arc::new(AtomicBool::new(false)), target: None, cache: None,
        }
    }

    pub fn set_icon(&mut self, key: &IconKey, image: Arc<Bgra>, now: Option<Instant>) -> bool {
        let Some(i) = self.slots.iter().position(|s| &s.key == key && s.image.is_none()) else { return false };
        self.slots[i].image = Some(image.clone());
        self.slots[i].arrived = now;
        if let (Some(cache), Some(rt)) = (self.cache.as_mut(), self.target.as_ref()) {
            cache.set_icon(rt, i, &image);
        }
        true
    }

    /// Marks the items that have an open window.
    pub fn set_windows(&mut self, windows: &[(String, isize)]) {
        for slot in &mut self.slots {
            slot.window = windows.iter().find(|(path, _)| *path == slot.item.path).map(|(_, hwnd)| *hwnd);
        }
        self.invalidate();
    }

    /// Moves slot `from` to `to` (drag reorder), keeping uploaded bitmaps in step.
    pub fn move_slot(&mut self, from: usize, to: usize) {
        super::reorder::move_item(&mut self.slots, from, to);
        if let Some(cache) = self.cache.as_mut() {
            super::reorder::move_item(&mut cache.icons, from, to);
        }
    }

    pub(super) fn resize_target(&mut self, size: D2D_SIZE_U) {
        // SAFETY: Live target of our own window.
        if self.target.as_ref().is_some_and(|rt| unsafe { rt.Resize(&size) }.is_err()) {
            (self.target, self.cache) = (None, None);
        }
    }

    fn ensure_target(&mut self) -> windows::core::Result<()> {
        if self.target.is_some() {
            return Ok(());
        }
        let mut rc = RECT::default();
        // SAFETY: Our own window handle.
        unsafe { GetClientRect(self.hwnd, &mut rc)? };
        let dpi = BASE_DPI * self.scale;
        let props = D2D1_RENDER_TARGET_PROPERTIES {
            pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
            dpiX: dpi,
            dpiY: dpi,
            r#type: if self.shared.cfg.app.popup_view.software_render { D2D1_RENDER_TARGET_TYPE_SOFTWARE } else { D2D1_RENDER_TARGET_TYPE_DEFAULT },
            ..Default::default()
        };
        let size = D2D_SIZE_U { width: (rc.right - rc.left).max(1) as u32, height: (rc.bottom - rc.top).max(1) as u32 };
        let hwnd_props = D2D1_HWND_RENDER_TARGET_PROPERTIES { hwnd: self.hwnd, pixelSize: size, presentOptions: D2D1_PRESENT_OPTIONS_IMMEDIATELY };
        // SAFETY: Valid factory and our own window.
        let rt = unsafe { self.shared.d2d.CreateHwndRenderTarget(&props, &hwnd_props)? };
        // SAFETY: Live target; ClearType fringes on a transparent surface, so use grayscale text.
        unsafe { rt.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE) };
        crate::trace::mark("pop.rt_created");
        let base: &ID2D1RenderTarget = &rt;
        let mut cache = DrawCache::new(base, &self.shared.dwrite, &self.shared.cfg.theme, &self.shared.cfg.app.popup_view, &self.spec)?;
        for (i, slot) in self.slots.iter().enumerate() {
            if let Some(img) = &slot.image {
                cache.set_icon(base, i, img);
            }
        }
        crate::trace::mark("pop.cache_built");
        (self.target, self.cache) = (Some(rt), Some(cache));
        Ok(())
    }

    fn content_frame(&self, now: Instant) -> ContentFrame {
        let mut frame = match (self.content, self.shown_at) {
            (Some(anim), Some(t)) => anim.at(now.duration_since(t).as_secs_f64() * 1000.0),
            (Some(anim), None) => anim.at(0.0),
            _ => ContentFrame::REST,
        };
        if let Some((t, ms)) = self.fade_out {
            frame.opacity *= fade_out(now.duration_since(t).as_secs_f64() * 1000.0, ms);
        }
        frame
    }

    /// Draws the popup as it looks at `now`; returns true while an icon reveal is still fading in.
    /// Between BeginDraw/EndDraw.
    pub(super) fn paint_into(&self, rt: &ID2D1RenderTarget, cache: &DrawCache, now: Instant) -> bool {
        let fade = self.shared.cfg.app.animation.content_fade_ms;
        let reveals: Vec<f32> = self.slots.iter().map(|s| s.arrived.map_or(1.0, |t| reveal(now.duration_since(t).as_secs_f64() * 1000.0, fade))).collect();
        let titles: Vec<String> = self.slots.iter().map(|s| s.item.title.clone()).collect();
        let running: Vec<bool> = self.slots.iter().map(|s| s.window.is_some()).collect();
        let states = self.drop_states();
        let cfg = &self.shared.cfg;
        let (palette, popup) = if self.theme.dark { (&cfg.theme.dark, &cfg.theme.popup_dark) } else { (&cfg.theme.light, &cfg.theme.popup_light) };
        let scene = Scene {
            layout: &self.layout, title: &self.spec.title, titles: &titles,
            look: Look { palette, popup, accent_tint: self.theme.accent_tint, backdrop: self.backdrop },
            view: &cfg.app.popup_view, running: &running, drop: self.drop_view(&states), hover: self.hover, pressed: self.pressed, scroll: self.scroll,
            content: self.content_frame(now), reveal: &reveals, scale: self.scale,
            keys: KeyView { query: &self.search.query, selected: self.search.selected, no_match: &self.menu.no_match },
            field: self.field_view(now),
        };
        draw(rt, cache, &scene);
        reveals.iter().any(|r| *r < 1.0)
    }

    /// Draws one frame; returns true while an icon reveal is still fading in.
    pub fn render(&mut self) -> bool {
        if self.ensure_target().is_err() {
            return false;
        }
        let (Some(rt), Some(cache)) = (self.target.as_ref(), self.cache.as_ref()) else { return false };
        // SAFETY: BeginDraw/EndDraw pair on a live target.
        let (fading, result) = unsafe {
            rt.BeginDraw();
            let fading = self.paint_into(rt, cache, Instant::now());
            (fading, rt.EndDraw(None, None))
        };
        if matches!(&result, Err(e) if e.code() == D2DERR_RECREATE_TARGET) {
            (self.target, self.cache) = (None, None);
        }
        fading
    }
}
