//! Checks that a software HWND render target keeps per-pixel alpha (acrylic shows through cleared
//! pixels) exactly like a hardware one. Uses a cloaked (never shown), never-activated window; run with
//! `cargo test present -- --ignored`.

use windows::Win32::Foundation::{BOOL, HWND};
use windows::Win32::Graphics::Direct2D::Common::{D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT, D2D_SIZE_U};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1Factory, D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_HWND_RENDER_TARGET_PROPERTIES,
    D2D1_PRESENT_OPTIONS_IMMEDIATELY, D2D1_RENDER_TARGET_PROPERTIES, D2D1_RENDER_TARGET_TYPE, D2D1_RENDER_TARGET_TYPE_HARDWARE,
    D2D1_RENDER_TARGET_TYPE_SOFTWARE,
};
use windows::Win32::Graphics::Dwm::{DwmFlush, DwmSetWindowAttribute, DWMWA_CLOAK};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleDC, CreateDIBSection, GetDC, ReleaseDC, SRCCOPY, DeleteDC, DeleteObject, SelectObject, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS,
};
use windows::Win32::Storage::Xps::{PrintWindow, PRINT_WINDOW_FLAGS};
use windows::Win32::UI::WindowsAndMessaging::{ShowWindow, SW_SHOWNOACTIVATE};

use super::window::{apply_dwm, create, destroy, CreateParams};
use crate::ui_common::d2d::rect;
use crate::ui_common::RectF;

const SIZE: i32 = 64;
const ORIGIN: i32 = 0;
const PW_RENDERFULLCONTENT: u32 = 2;
const MARKER: u8 = 0x7F;
const SETTLE_MS: u64 = 100;
/// Centre pixels (BGRA) of the painted and the cleared half.
type Pair = ([u8; 4], [u8; 4]);
const RED: D2D1_COLOR_F = D2D1_COLOR_F { r: 1.0, g: 0.0, b: 0.0, a: 1.0 };

fn draw(f: &ID2D1Factory, hwnd: HWND, kind: D2D1_RENDER_TARGET_TYPE) {
    let props = D2D1_RENDER_TARGET_PROPERTIES {
        r#type: kind,
        pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
        ..Default::default()
    };
    let size = D2D_SIZE_U { width: SIZE as u32, height: SIZE as u32 };
    let hp = D2D1_HWND_RENDER_TARGET_PROPERTIES { hwnd, pixelSize: size, presentOptions: D2D1_PRESENT_OPTIONS_IMMEDIATELY };
    // SAFETY: Live factory and window; one draw pair.
    unsafe {
        let rt = f.CreateHwndRenderTarget(&props, &hp).unwrap();
        let brush = rt.CreateSolidColorBrush(&RED, None).unwrap();
        rt.BeginDraw();
        rt.Clear(Some(&D2D1_COLOR_F::default()));
        rt.FillRectangle(&rect(RectF::new(0.0, 0.0, SIZE as f32 / 2.0, SIZE as f32)), &brush);
        rt.EndDraw(None, None).unwrap();
        let _ = DwmFlush();
    }
}

/// Painted and cleared centre pixels, read through DWM (`PrintWindow`) or from the GDI surface.
fn capture(hwnd: HWND, gdi: bool) -> Pair {
    let header = BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: SIZE, biHeight: -SIZE, biPlanes: 1, biBitCount: 32, ..Default::default() };
    let info = BITMAPINFO { bmiHeader: header, ..Default::default() };
    // SAFETY: DIB section and DC are created, used and freed here; bits stay valid while the bitmap lives.
    unsafe {
        let dc = CreateCompatibleDC(None);
        let mut bits = std::ptr::null_mut();
        let bmp = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, None, 0).unwrap();
        let px = std::slice::from_raw_parts_mut(bits.cast::<u8>(), (SIZE * SIZE * 4) as usize);
        px.fill(MARKER);
        let old = SelectObject(dc, bmp);
        if gdi {
            let src = GetDC(hwnd);
            let _ = BitBlt(dc, 0, 0, SIZE, SIZE, src, 0, 0, SRCCOPY);
            ReleaseDC(hwnd, src);
        } else {
            let _ = PrintWindow(hwnd, dc, PRINT_WINDOW_FLAGS(PW_RENDERFULLCONTENT));
        }
        let at = |x: i32| -> [u8; 4] { let i = ((SIZE / 2 * SIZE + x) * 4) as usize; [px[i], px[i + 1], px[i + 2], px[i + 3]] };
        let out = (at(SIZE / 4), at(SIZE * 3 / 4));
        SelectObject(dc, old);
        let _ = DeleteObject(bmp);
        let _ = DeleteDC(dc);
        out
    }
}

fn run(kind: D2D1_RENDER_TARGET_TYPE) -> (Pair, Pair) {
    let p = CreateParams { class: "AppGroupRsPresentProbe", pos: (ORIGIN, ORIGIN), size: (SIZE, SIZE), topmost: false, probe: false };
    let hwnd = create(&p).unwrap();
    // SAFETY: Our own window, cloaked before it is shown (composed but never on screen), never activated.
    unsafe {
        let cloak = BOOL::from(true);
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_CLOAK, std::ptr::from_ref(&cloak).cast(), std::mem::size_of::<BOOL>() as u32);
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
    }
    apply_dwm(hwnd, true, true);
    // SAFETY: Plain factory creation.
    let f: ID2D1Factory = unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None) }.unwrap();
    draw(&f, hwnd, kind);
    std::thread::sleep(std::time::Duration::from_millis(SETTLE_MS));
    let out = (capture(hwnd, false), capture(hwnd, true));
    destroy(hwnd);
    out
}

#[test]
#[ignore = "creates a cloaked window"]
fn software_target_keeps_alpha_like_hardware() {
    let (hw, sw) = (run(D2D1_RENDER_TARGET_TYPE_HARDWARE), run(D2D1_RENDER_TARGET_TYPE_SOFTWARE));
    eprintln!("hardware print={:?} gdi={:?}; software print={:?} gdi={:?}", hw.0, hw.1, sw.0, sw.1);
    assert_eq!(sw, hw, "software and hardware targets must present the same pixels");
    let (painted, cleared) = sw.1;
    assert_eq!(painted[3], u8::MAX, "painted pixel is opaque");
    assert_eq!(cleared[3], 0, "cleared pixel stays transparent for the backdrop");
}
