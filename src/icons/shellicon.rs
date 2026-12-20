use std::path::Path;

use windows::core::PCWSTR;
use windows::Win32::Foundation::SIZE;
use windows::Win32::Graphics::Gdi::DeleteObject;
use windows::Win32::Storage::FileSystem::FILE_FLAGS_AND_ATTRIBUTES;
use windows::Win32::UI::Controls::{IImageList, ILD_TRANSPARENT};
use windows::Win32::UI::Shell::{
    ExtractIconExW, IShellItemImageFactory, SHCreateItemFromParsingName, SHDefExtractIconW, SHGetFileInfoW,
    SHGetImageList, SHFILEINFOW, SHGFI_SYSICONINDEX, SHIL_JUMBO, SIIGBF_BIGGERSIZEOK, SIIGBF_ICONONLY,
};
use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, HICON};

use super::bitmap::Bgra;
use super::error::IconError;
use super::wic::{wide, Wic};

/// Owns an HICON and destroys it on drop.
struct IconHandle(HICON);

impl Drop for IconHandle {
    fn drop(&mut self) {
        // SAFETY: The handle came from a shell extraction call and is owned here.
        unsafe {
            let _ = DestroyIcon(self.0);
        }
    }
}

fn convert(wic: &Wic, icon: HICON) -> Result<Bgra, IconError> {
    let handle = IconHandle(icon);
    wic.from_hicon(handle.0).map(trim_small_content)
}

/// Small icons (16/32 px) come back unscaled inside the 256 px list image; crop to the content
/// so the caller scales it up to the full canvas.
fn trim_small_content(img: Bgra) -> Bgra {
    let limit = crate::config::embedded_app().icons.upscale_below_px;
    match img.content_bounds() {
        Some((x, y, w, h)) if w.max(h) < limit => img.crop(x, y, w, h),
        _ => img,
    }
}

/// Jumbo (256 px) system image list icon for a file or folder, without overlays.
pub fn jumbo(wic: &Wic, path: &Path) -> Result<Bgra, IconError> {
    let name = wide(&path.to_string_lossy());
    let mut info = SHFILEINFOW::default();
    // SAFETY: NUL-terminated path and a live SHFILEINFOW of the declared size.
    let ok = unsafe {
        SHGetFileInfoW(PCWSTR(name.as_ptr()), FILE_FLAGS_AND_ATTRIBUTES(0), Some(&mut info), std::mem::size_of::<SHFILEINFOW>() as u32, SHGFI_SYSICONINDEX)
    };
    if ok == 0 {
        return Err(IconError::NotFound(path.display().to_string()));
    }
    // SAFETY: The image list is a shared system object; GetIcon returns an icon owned by us.
    let icon = unsafe {
        let list: IImageList = SHGetImageList(SHIL_JUMBO as i32)?;
        list.GetIcon(info.iIcon, ILD_TRANSPARENT.0)?
    };
    convert(wic, icon)
}

/// Icon `index` of a file at `size` px (resource icon sizes are honoured), falling back to the 32 px large icon.
pub fn from_location(wic: &Wic, file: &str, index: i32, size: u32) -> Result<Bgra, IconError> {
    let name = wide(file);
    let mut large = HICON::default();
    // SAFETY: NUL-terminated path and a live out-pointer; the icon is owned by us afterwards.
    let hr = unsafe { SHDefExtractIconW(PCWSTR(name.as_ptr()), index, 0, Some(&mut large), None, size & 0xFFFF) };
    if hr.is_ok() && !large.is_invalid() {
        return convert(wic, large);
    }
    // SAFETY: Same contract; one large icon is requested into a live out-pointer.
    let count = unsafe { ExtractIconExW(PCWSTR(name.as_ptr()), index, Some(&mut large), None, 1) };
    if count == 0 || large.is_invalid() {
        return Err(IconError::Empty(file.to_string()));
    }
    convert(wic, large)
}

/// Shell thumbnail/icon via IShellItemImageFactory; works for files, folders and `shell:` names.
pub fn shell_item_image(wic: &Wic, parsing_name: &str, size: u32) -> Result<Bgra, IconError> {
    let name = wide(parsing_name);
    let edge = size as i32;
    // SAFETY: NUL-terminated name; the returned HBITMAP is owned here and deleted after conversion.
    unsafe {
        let factory: IShellItemImageFactory = SHCreateItemFromParsingName(PCWSTR(name.as_ptr()), None)?;
        let hbitmap = factory.GetImage(SIZE { cx: edge, cy: edge }, SIIGBF_BIGGERSIZEOK | SIIGBF_ICONONLY)?;
        let result = wic.from_hbitmap(hbitmap);
        let _ = DeleteObject(hbitmap);
        result
    }
}
