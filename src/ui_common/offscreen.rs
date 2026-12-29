//! Renders through the normal D2D code into a WIC bitmap (screenshots without any window).

use windows::Win32::Graphics::Direct2D::Common::{D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_PIXEL_FORMAT};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1Factory, ID2D1RenderTarget, D2D1_FACTORY_TYPE_SINGLE_THREADED,
    D2D1_RENDER_TARGET_PROPERTIES, D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, IWICBitmap, IWICImagingFactory, GUID_WICPixelFormat32bppPBGRA, WICBitmapCacheOnLoad,
};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};

use crate::icons::Bgra;

const BYTES_PER_PIXEL: u32 = 4;

/// A WIC bitmap with its render target, repainted as often as needed; COM must be initialised.
pub struct Canvas {
    bitmap: IWICBitmap,
    rt: ID2D1RenderTarget,
    width: u32,
    height: u32,
}

impl Canvas {
    pub fn new(width: u32, height: u32, dpi: f32) -> windows::core::Result<Self> {
        // SAFETY: Factories are local; the target keeps what it needs alive.
        unsafe {
            let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
            let d2d: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let bitmap = wic.CreateBitmap(width, height, &GUID_WICPixelFormat32bppPBGRA, WICBitmapCacheOnLoad)?;
            let props = D2D1_RENDER_TARGET_PROPERTIES {
                pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
                dpiX: dpi,
                dpiY: dpi,
                ..Default::default()
            };
            let rt = d2d.CreateWicBitmapRenderTarget(&bitmap, &props)?;
            rt.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            Ok(Self { bitmap, rt, width, height })
        }
    }

    /// Clears to transparent, draws, and returns the premultiplied BGRA pixels.
    pub fn paint(&mut self, draw: impl FnOnce(&ID2D1RenderTarget)) -> windows::core::Result<Vec<u8>> {
        // SAFETY: BeginDraw/EndDraw pair; the pixel buffer is sized for the bitmap.
        unsafe {
            self.rt.BeginDraw();
            self.rt.Clear(None);
            draw(&self.rt);
            self.rt.EndDraw(None, None)?;
            let mut data = vec![0u8; (self.width * self.height * BYTES_PER_PIXEL) as usize];
            self.bitmap.CopyPixels(std::ptr::null(), self.width * BYTES_PER_PIXEL, &mut data)?;
            Ok(data)
        }
    }
}

/// Draws `draw` on a `width` x `height` pixel premultiplied target at `dpi`; COM must be initialised.
pub fn render(width: u32, height: u32, dpi: f32, draw: impl FnOnce(&ID2D1RenderTarget)) -> windows::core::Result<Bgra> {
    let data = Canvas::new(width, height, dpi)?.paint(draw)?;
    Ok(Bgra::from_premultiplied(width, height, data).unwrap_or_else(|| Bgra::transparent(width, height)))
}
