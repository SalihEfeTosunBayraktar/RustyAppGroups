//! Creates a form window: class, size on the cursor's monitor, Mica, dark frame, drop target.

use std::cell::{Cell, RefCell};
use std::ffi::c_void;

use windows::core::PCWSTR;
use windows::Win32::Foundation::{BOOL, HINSTANCE, HWND, POINT, RECT};
use windows::Win32::Graphics::Dwm::{
    DwmExtendFrameIntoClientArea, DwmSetWindowAttribute, DWMSBT_MAINWINDOW, DWMWA_SYSTEMBACKDROP_TYPE,
    DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWINDOWATTRIBUTE,
};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTONEAREST};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Ole::OleInitialize;
use windows::Win32::UI::Controls::MARGINS;
use windows::Win32::UI::WindowsAndMessaging::*;

use super::ole;
use super::screen::Screen;
use super::window_proc::proc;
use super::window_state::{FormWindow, WM_FORMS_DROP};
use crate::config::ConfigBundle;
use crate::paths::DataPaths;
use crate::ui_common::dpi::{monitor_dpi, scale_of};
use crate::AppError;

thread_local! {
    static OLE_READY: Cell<bool> = const { Cell::new(false) };
}

pub struct FormParams {
    pub screen: Box<dyn Screen>,
    pub size: [f32; 2],
    pub dark: bool,
    /// `false` creates the window without ever showing it (smoke tests, RAM probes).
    pub visible: bool,
    pub cfg: ConfigBundle,
    pub paths: DataPaths,
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// OLE (drag and drop) once per UI thread; COM is already an STA there.
fn ensure_ole() {
    if !OLE_READY.with(Cell::get) {
        // SAFETY: Kept initialised for the thread's lifetime.
        let ok = unsafe { OleInitialize(None) }.is_ok();
        OLE_READY.with(|c| c.set(ok));
    }
}

fn set_attr<T>(hwnd: HWND, attr: DWMWINDOWATTRIBUTE, value: &T) -> bool {
    // SAFETY: `value` is a live attribute value of the size passed.
    unsafe { DwmSetWindowAttribute(hwnd, attr, std::ptr::from_ref(value).cast::<c_void>(), std::mem::size_of::<T>() as u32) }.is_ok()
}

/// Windows 11 Mica behind the whole client area; false where unsupported.
pub fn apply_mica(hwnd: HWND) -> bool {
    if !set_attr(hwnd, DWMWA_SYSTEMBACKDROP_TYPE, &DWMSBT_MAINWINDOW) {
        return false;
    }
    let margins = MARGINS { cxLeftWidth: -1, cxRightWidth: -1, cyTopHeight: -1, cyBottomHeight: -1 };
    // SAFETY: Extends the frame so the backdrop shows through the client area.
    unsafe { DwmExtendFrameIntoClientArea(hwnd, &margins) }.is_ok()
}

pub fn set_dark(hwnd: HWND, dark: bool) {
    set_attr(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, &BOOL::from(dark));
}

/// Window rectangle of `size` DIPs centred on the work area of the cursor's monitor.
fn placement(size: [f32; 2]) -> (i32, i32, i32, i32) {
    let mut pt = POINT::default();
    // SAFETY: Plain cursor and monitor queries into stack locals.
    unsafe {
        let _ = GetCursorPos(&mut pt);
        let monitor = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(monitor, &mut info);
        let work: RECT = info.rcWork;
        let scale = scale_of(monitor_dpi(monitor));
        let w = ((size[0] * scale) as i32).min(work.right - work.left);
        let h = ((size[1] * scale) as i32).min(work.bottom - work.top);
        (work.left + (work.right - work.left - w) / 2, work.top + (work.bottom - work.top - h) / 2, w, h)
    }
}

fn register_class(module: HINSTANCE, class: &[u16], resource_id: u16) {
    // SAFETY: Repeat registration fails harmlessly; the icon comes from our own resources.
    unsafe {
        let icon = LoadIconW(module, PCWSTR(resource_id as usize as *const u16)).unwrap_or_default();
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(proc),
            hInstance: module,
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hIcon: icon,
            hIconSm: icon,
            lpszClassName: PCWSTR(class.as_ptr()),
            ..Default::default()
        };
        RegisterClassExW(&wc);
    }
}

/// Creates (and unless `visible` is false, shows) a form window owning `p.screen`.
pub fn open(p: FormParams) -> Result<HWND, AppError> {
    ensure_ole();
    let err = |e: windows::core::Error| AppError::Config(format!("form window: {e}"));
    let forms = &p.cfg.app.forms;
    let (class, title) = (wide(&forms.window_class), wide(&p.screen.title()));
    let (x, y, w, h) = placement(p.size);
    // SAFETY: Class registration and window creation with live strings.
    let hwnd = unsafe {
        let module = HINSTANCE(GetModuleHandleW(None).map_err(err)?.0);
        register_class(module, &class, p.cfg.app.tray.main_icon_resource_id);
        CreateWindowExW(WS_EX_APPWINDOW, PCWSTR(class.as_ptr()), PCWSTR(title.as_ptr()), WS_OVERLAPPEDWINDOW, x, y, w, h, None, None, module, None).map_err(err)?
    };
    let accepts_drop = p.screen.accepts_drop();
    let mut state = FormWindow::new(hwnd, p.cfg.clone(), p.screen, p.paths, p.dark).map_err(err)?;
    state.mica = forms.mica && apply_mica(hwnd);
    set_dark(hwnd, p.dark);
    if accepts_drop {
        let (tx, rx) = std::sync::mpsc::channel();
        if ole::register(hwnd, WM_FORMS_DROP, tx) {
            state.drops = Some(rx);
        }
    }
    let cell = Box::into_raw(Box::new(RefCell::new(state)));
    // SAFETY: Ownership moves to the window; reclaimed in WM_NCDESTROY.
    unsafe {
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, cell as isize);
        if p.visible {
            let _ = ShowWindow(hwnd, SW_SHOWNORMAL);
            let _ = SetForegroundWindow(hwnd);
        }
        super::window_proc::dispatch(hwnd, &*cell, super::screen::Event::Opened);
    }
    Ok(hwnd)
}

/// Brings an existing form window to the front; false when `hwnd` is gone.
pub fn activate(hwnd: HWND) -> bool {
    // SAFETY: A stale handle simply fails IsWindow.
    unsafe {
        if !IsWindow(hwnd).as_bool() {
            return false;
        }
        if IsIconic(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_RESTORE);
        }
        let _ = SetForegroundWindow(hwnd);
    }
    true
}
