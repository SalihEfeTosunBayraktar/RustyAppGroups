//! Direct2D target of the preview window (rebuilt on each show, as its size changes).

use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Direct2D::Common::{D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_PIXEL_FORMAT, D2D_SIZE_U};
use windows::Win32::Graphics::Direct2D::{
    ID2D1HwndRenderTarget, ID2D1RenderTarget, D2D1_HWND_RENDER_TARGET_PROPERTIES, D2D1_PRESENT_OPTIONS_IMMEDIATELY,
    D2D1_RENDER_TARGET_PROPERTIES, D2D1_RENDER_TARGET_TYPE_DEFAULT, D2D1_RENDER_TARGET_TYPE_SOFTWARE,
    D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::UI::WindowsAndMessaging::GetClientRect;

use super::render::{draw, Formats, Res, Scene};
use crate::popup::window_state::Shared;
use crate::ui_common::dpi::BASE_DPI;

pub struct Surface {
    target: ID2D1HwndRenderTarget,
    res: Res,
}

impl Surface {
    pub fn new(shared: &Shared, hwnd: HWND, scale: f32, formats: Formats) -> windows::core::Result<Self> {
        let mut rc = RECT::default();
        // SAFETY: Our own window handle.
        unsafe { GetClientRect(hwnd, &mut rc)? };
        let software = shared.cfg.app.popup_view.software_render;
        let props = D2D1_RENDER_TARGET_PROPERTIES {
            pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
            dpiX: BASE_DPI * scale,
            dpiY: BASE_DPI * scale,
            r#type: if software { D2D1_RENDER_TARGET_TYPE_SOFTWARE } else { D2D1_RENDER_TARGET_TYPE_DEFAULT },
            ..Default::default()
        };
        let size = D2D_SIZE_U { width: (rc.right - rc.left).max(1) as u32, height: (rc.bottom - rc.top).max(1) as u32 };
        let hwnd_props = D2D1_HWND_RENDER_TARGET_PROPERTIES { hwnd, pixelSize: size, presentOptions: D2D1_PRESENT_OPTIONS_IMMEDIATELY };
        // SAFETY: Valid factory and our own window.
        let target = unsafe { shared.d2d.CreateHwndRenderTarget(&props, &hwnd_props)? };
        // SAFETY: Live target; grayscale text as in the popup.
        unsafe { target.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE) };
        let base: &ID2D1RenderTarget = &target;
        let res = formats.into_res(base)?;
        Ok(Self { target, res })
    }

    /// Draws one frame; an error (lost target) is ignored, the next show rebuilds the surface.
    pub fn draw(&self, scene: &Scene) {
        let rt: &ID2D1RenderTarget = &self.target;
        // SAFETY: BeginDraw/EndDraw pair on a live target.
        unsafe {
            rt.BeginDraw();
            draw(rt, &self.res, scene);
            let _ = rt.EndDraw(None, None);
        }
    }
}
