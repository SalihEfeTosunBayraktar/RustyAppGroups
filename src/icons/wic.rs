use std::path::Path;

use windows::core::{Interface, GUID, PCWSTR};
use windows::Win32::Foundation::{E_FAIL, GENERIC_READ};
use windows::Win32::Graphics::Gdi::{HBITMAP, HPALETTE};
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER, STREAM_SEEK_CUR};
use windows::Win32::UI::WindowsAndMessaging::HICON;

use super::bitmap::Bgra;
use super::error::IconError;

const BYTES_PER_PIXEL: u32 = 4;
const PNG_HEADROOM: usize = 4096;

fn fail() -> IconError {
    IconError::Windows("image buffer size mismatch".into())
}

pub(super) fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// WIC factory wrapper; create and use on one COM-initialised thread.
pub struct Wic {
    factory: IWICImagingFactory,
}

impl Wic {
    pub fn new() -> Result<Self, IconError> {
        // SAFETY: In-process factory creation on a COM-initialised thread.
        let factory = unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)? };
        Ok(Self { factory })
    }

    /// Straight BGRA pixels of any WIC source.
    fn read_pixels(&self, source: &IWICBitmapSource) -> Result<Bgra, IconError> {
        // SAFETY: Converter and buffers are local; buffer length matches stride * height.
        unsafe {
            let conv = self.factory.CreateFormatConverter()?;
            conv.Initialize(source, &GUID_WICPixelFormat32bppBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
            let (mut w, mut h) = (0u32, 0u32);
            conv.GetSize(&mut w, &mut h)?;
            let mut data = vec![0u8; (w * h * BYTES_PER_PIXEL) as usize];
            conv.CopyPixels(std::ptr::null(), w * BYTES_PER_PIXEL, &mut data)?;
            Bgra::from_raw(w, h, data).ok_or_else(fail)
        }
    }

    pub fn from_hicon(&self, icon: HICON) -> Result<Bgra, IconError> {
        // SAFETY: `icon` is a live handle owned by the caller.
        let bitmap = unsafe { self.factory.CreateBitmapFromHICON(icon)? };
        self.read_pixels(&bitmap.cast()?)
    }

    pub fn from_hbitmap(&self, hbitmap: HBITMAP) -> Result<Bgra, IconError> {
        // SAFETY: `hbitmap` is a live handle owned by the caller.
        let bitmap = unsafe { self.factory.CreateBitmapFromHBITMAP(hbitmap, HPALETTE::default(), WICBitmapUseAlpha)? };
        self.read_pixels(&bitmap.cast()?)
    }

    /// Decodes an image file; multi-frame files (ICO) yield the largest frame.
    pub fn decode_file(&self, path: &Path) -> Result<Bgra, IconError> {
        let name = wide(&path.to_string_lossy());
        // SAFETY: NUL-terminated path; decoder objects are local.
        unsafe {
            let decoder = self.factory.CreateDecoderFromFilename(PCWSTR(name.as_ptr()), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)?;
            let mut best: Option<Bgra> = None;
            for i in 0..decoder.GetFrameCount()? {
                let frame = self.read_pixels(&decoder.GetFrame(i)?.cast()?)?;
                if best.as_ref().is_none_or(|b| frame.width > b.width) {
                    best = Some(frame);
                }
            }
            best.ok_or_else(fail)
        }
    }

    /// High-quality resize (cubic); scaling happens in premultiplied space.
    pub fn scale(&self, src: &Bgra, width: u32, height: u32) -> Result<Bgra, IconError> {
        if src.width == width && src.height == height {
            return Ok(src.clone());
        }
        let pm = src.premultiplied();
        // SAFETY: Source buffer outlives the bitmap use; scaler output buffer is sized for width * height.
        unsafe {
            let bitmap = self.factory.CreateBitmapFromMemory(src.width, src.height, &GUID_WICPixelFormat32bppPBGRA, src.width * BYTES_PER_PIXEL, &pm)?;
            let scaler = self.factory.CreateBitmapScaler()?;
            scaler.Initialize(&bitmap, width, height, WICBitmapInterpolationModeHighQualityCubic)?;
            let mut out = vec![0u8; (width * height * BYTES_PER_PIXEL) as usize];
            scaler.CopyPixels(std::ptr::null(), width * BYTES_PER_PIXEL, &mut out)?;
            Bgra::from_premultiplied(width, height, out).ok_or_else(fail)
        }
    }

    pub fn encode_png(&self, img: &Bgra) -> Result<Vec<u8>, IconError> {
        let mut buf = vec![0u8; img.data.len() * 2 + PNG_HEADROOM];
        // SAFETY: The stream writes into `buf`, which outlives every use of the stream here.
        unsafe {
            let stream = self.factory.CreateStream()?;
            stream.InitializeFromMemory(&buf)?;
            self.write_png(&stream.cast()?, img)?;
            let mut end = 0u64;
            stream.Seek(0, STREAM_SEEK_CUR, Some(&mut end))?;
            buf.truncate(end as usize);
        }
        Ok(buf)
    }

    unsafe fn write_png(&self, stream: &windows::Win32::System::Com::IStream, img: &Bgra) -> windows::core::Result<()> {
        let encoder = self.factory.CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null())?;
        encoder.Initialize(stream, WICBitmapEncoderNoCache)?;
        let mut frame: Option<IWICBitmapFrameEncode> = None;
        encoder.CreateNewFrame(&mut frame, std::ptr::null_mut())?;
        let frame = frame.ok_or(windows::core::Error::from(E_FAIL))?;
        frame.Initialize(None)?;
        frame.SetSize(img.width, img.height)?;
        let mut format: GUID = GUID_WICPixelFormat32bppBGRA;
        frame.SetPixelFormat(&mut format)?;
        frame.WritePixels(img.height, img.width * BYTES_PER_PIXEL, &img.data)?;
        frame.Commit()?;
        encoder.Commit()
    }
}
