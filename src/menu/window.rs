//! The menu's own layered window: per-pixel alpha, never activated, owned by the window it serves.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use windows::core::PCWSTR;
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, SelectObject, AC_SRC_ALPHA, AC_SRC_OVER, BITMAPINFO,
    BITMAPINFOHEADER, BI_RGB, BLENDFUNCTION, DIB_RGB_COLORS,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Accessibility::{UiaReturnRawElementProvider, UiaRootObjectId};
use windows::Win32::UI::WindowsAndMessaging::*;

use super::access::{self, Tree};
use super::draw::Painter;
use super::model::{Machine, Step};
use crate::ui_common::offscreen::Canvas;

/// Posted to the menu: close; run row `wparam`; just wake the loop.
pub const WM_MENU_CANCEL: u32 = WM_APP + 0x70;
pub const WM_MENU_PICK: u32 = WM_APP + 0x71;

/// How the menu ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// Row index into the entries.
    Picked(usize),
    Dismissed,
    /// Closed by a right press outside, at this screen point.
    RightOutside(i32, i32),
}

pub struct State {
    pub painter: Painter,
    pub machine: Machine,
    pub canvas: Canvas,
    pub scale: f32,
    /// Top-left of the window, screen px.
    pub origin: (i32, i32),
    pub size: (i32, i32),
}

/// Shared between the window procedure and the modal loop.
pub struct Menu {
    pub state: RefCell<State>,
    pub tree: Rc<Tree>,
    pub done: Cell<Option<Outcome>>,
}

impl State {
    /// Screen px to panel DIPs.
    pub fn panel(&self, (x, y): (i32, i32)) -> (f32, f32) {
        let shadow = self.painter.view.shadow;
        ((x - self.origin.0) as f32 / self.scale - shadow, (y - self.origin.1) as f32 / self.scale - shadow)
    }

    /// Repaints and hands the picture to the window manager.
    pub fn present(&mut self, hwnd: HWND) -> windows::core::Result<()> {
        let (painter, selected) = (&self.painter, self.machine.selected);
        let mut drawn = Ok(());
        let pixels = self.canvas.paint(|rt| drawn = painter.draw(rt, selected))?;
        drawn?;
        push(hwnd, &pixels, self.origin, self.size)
    }
}

/// `UpdateLayeredWindow` with premultiplied BGRA pixels.
fn push(hwnd: HWND, pixels: &[u8], at: (i32, i32), size: (i32, i32)) -> windows::core::Result<()> {
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: size.0,
            biHeight: -size.1,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let (pos, extent, zero) = (POINT { x: at.0, y: at.1 }, SIZE { cx: size.0, cy: size.1 }, POINT::default());
    let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
    // SAFETY: The DIB holds width*height*4 bytes, as `pixels` does; DC and bitmap are released here.
    unsafe {
        let dc = CreateCompatibleDC(None);
        let mut bits = std::ptr::null_mut();
        let result = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, None, 0).and_then(|bitmap| {
            std::ptr::copy_nonoverlapping(pixels.as_ptr(), bits.cast::<u8>(), pixels.len());
            let old = SelectObject(dc, bitmap);
            let result = UpdateLayeredWindow(hwnd, None, Some(&pos), Some(&extent), dc, Some(&zero), COLORREF(0), Some(&blend), ULW_ALPHA);
            SelectObject(dc, old);
            let _ = DeleteObject(bitmap);
            result
        });
        let _ = DeleteDC(dc);
        result
    }
}

/// Creates the hidden menu window of `menu`; `menu` must outlive it (see `destroy`).
pub fn create(owner: HWND, class: &str, menu: &Menu) -> windows::core::Result<HWND> {
    let class: Vec<u16> = class.encode_utf16().chain([0]).collect();
    let (origin, size) = {
        let s = menu.state.borrow();
        (s.origin, s.size)
    };
    let ex = WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_LAYERED | WS_EX_NOACTIVATE;
    // SAFETY: Class registration (repeats fail harmlessly) and creation with live strings.
    unsafe {
        let module = HINSTANCE(GetModuleHandleW(None)?.0);
        let wc = WNDCLASSW {
            lpfnWndProc: Some(proc),
            hInstance: module,
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: PCWSTR(class.as_ptr()),
            ..Default::default()
        };
        RegisterClassW(&wc);
        let hwnd = CreateWindowExW(ex, PCWSTR(class.as_ptr()), PCWSTR::null(), WS_POPUP, origin.0, origin.1, size.0, size.1, owner, None, module, None)?;
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, std::ptr::from_ref(menu) as isize);
        Ok(hwnd)
    }
}

pub fn destroy(hwnd: HWND) {
    // SAFETY: Our own window; a destroyed one (its owner went first) is left alone.
    unsafe {
        if IsWindow(hwnd).as_bool() {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            access::release(hwnd);
            let _ = DestroyWindow(hwnd);
        }
    }
}

/// Ends the menu once; the posted message wakes the loop when this came in as a sent message.
fn finish(hwnd: HWND, menu: &Menu, outcome: Outcome) {
    if menu.done.get().is_none() {
        menu.done.set(Some(outcome));
        // SAFETY: Posting to our own window.
        unsafe {
            let _ = PostMessageW(hwnd, WM_NULL, WPARAM(0), LPARAM(0));
        }
    }
}

/// Applies what the logic decided. `at` is the screen point of a pointer message.
pub fn apply(hwnd: HWND, menu: &Menu, step: Step, at: (i32, i32)) {
    match step {
        Step::Nothing => {}
        Step::Redraw => {
            let selected = {
                let Ok(mut s) = menu.state.try_borrow_mut() else { return };
                let _ = s.present(hwnd);
                s.machine.selected
            };
            menu.tree.focus(selected);
        }
        Step::Pick(row) => finish(hwnd, menu, Outcome::Picked(row)),
        Step::Close => finish(hwnd, menu, Outcome::Dismissed),
        Step::RightOutside => finish(hwnd, menu, Outcome::RightOutside(at.0, at.1)),
    }
}

fn pointer(hwnd: HWND, menu: &Menu, msg: u32, lparam: LPARAM) {
    let mut pt = POINT { x: i32::from(lparam.0 as u16 as i16), y: i32::from((lparam.0 >> 16) as u16 as i16) };
    let (step, at) = {
        let Ok(mut s) = menu.state.try_borrow_mut() else { return };
        // Client coordinates of a layered popup are window coordinates
        pt.x += s.origin.0;
        pt.y += s.origin.1;
        let (x, y) = s.panel((pt.x, pt.y));
        let step = match msg {
            WM_MOUSEMOVE => s.machine.pointer_move(x, y),
            WM_LBUTTONDOWN | WM_MBUTTONDOWN => s.machine.pointer_down(x, y, false),
            WM_RBUTTONDOWN => s.machine.pointer_down(x, y, true),
            _ => s.machine.pointer_up(x, y),
        };
        (step, (pt.x, pt.y))
    };
    apply(hwnd, menu, step, at);
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let Some(menu) = (GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const Menu).as_ref() else {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    };
    match msg {
        WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_LBUTTONUP | WM_RBUTTONUP => pointer(hwnd, menu, msg, lparam),
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_CAPTURECHANGED if lparam.0 != hwnd.0 as isize => finish(hwnd, menu, Outcome::Dismissed),
        WM_MENU_CANCEL => finish(hwnd, menu, Outcome::Dismissed),
        WM_MENU_PICK => finish(hwnd, menu, Outcome::Picked(wparam.0)),
        // The owner took the menu with it
        WM_DESTROY => finish(hwnd, menu, Outcome::Dismissed),
        WM_GETOBJECT if lparam.0 as i32 == UiaRootObjectId => {
            return UiaReturnRawElementProvider(hwnd, wparam, lparam, &access::root(menu.tree.clone()));
        }
        _ => return DefWindowProcW(hwnd, msg, wparam, lparam),
    }
    LRESULT(0)
}
