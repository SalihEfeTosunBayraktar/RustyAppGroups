//! The app's own menu, used by the main window, the popup and the tray icons.

mod access;
mod draw;
mod modal;
pub mod model;
pub mod place;
mod window;

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Accessibility::UiaRect;
use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;

pub use model::{item, Entry, Item};
pub use place::Anchor;
pub use window::Outcome;

use crate::config::ConfigBundle;
use crate::icons::Bgra;
use crate::popup::monitor::geo_at;
use crate::shell::com::ComGuard;
use crate::ui_common::dpi::{dip_to_px, BASE_DPI};
use crate::ui_common::offscreen::{self, Canvas};

/// The menu exactly as its window shows it, `selected` highlighted (pictures and tests).
pub fn picture(cfg: &ConfigBundle, entries: &[Entry], selected: Option<usize>, dark: bool, scale: f32) -> windows::core::Result<Bgra> {
    let painter = draw::Painter::new(cfg, entries, dark)?;
    let (w, h) = painter.size();
    let mut drawn = Ok(());
    let image = offscreen::render(dip_to_px(w, scale) as u32, dip_to_px(h, scale) as u32, BASE_DPI * scale, |rt| drawn = painter.draw(rt, selected))?;
    drawn.map(|()| image)
}

/// Builds the menu for the monitor of `anchor`; nothing is shown yet.
fn prepare(cfg: &ConfigBundle, entries: &[Entry], anchor: Anchor, dark: bool, cursor: (i32, i32)) -> windows::core::Result<window::Menu> {
    let painter = draw::Painter::new(cfg, entries, dark)?;
    let (ax, ay) = anchor.point();
    let geo = geo_at(ax, ay);
    let scale = geo.scale;
    let shadow = painter.view.shadow;
    let panel = (dip_to_px(painter.layout.width, scale), dip_to_px(painter.layout.height, scale));
    let at = place::place(anchor, panel, geo.work);
    let origin = (at.0 - dip_to_px(shadow, scale), at.1 - dip_to_px(shadow, scale));
    let (w, h) = painter.size();
    let size = (dip_to_px(w, scale), dip_to_px(h, scale));
    let canvas = Canvas::new(size.0 as u32, size.1 as u32, BASE_DPI * scale)?;
    let screen = |x: f32, y: f32, w: f32, h: f32| UiaRect {
        left: f64::from(at.0 + dip_to_px(x, scale)),
        top: f64::from(at.1 + dip_to_px(y, scale)),
        width: f64::from(dip_to_px(w, scale)),
        height: f64::from(dip_to_px(h, scale)),
    };
    let rows = entries
        .iter()
        .zip(&painter.layout.rows)
        .enumerate()
        .filter_map(|(row, (e, r))| e.as_ref().map(|i| access::Row { row, name: i.label.clone(), rect: screen(r.left, r.top, r.width(), r.height()) }))
        .collect();
    let tree = Rc::new(access::Tree {
        hwnd: Cell::new(0),
        name: cfg.app.app.app_name.clone(),
        bounds: screen(0.0, 0.0, painter.layout.width, painter.layout.height),
        rows,
        selected: Cell::new(None),
    });
    let pointer = ((cursor.0 - at.0) as f32 / scale, (cursor.1 - at.1) as f32 / scale);
    let machine = model::Machine::new(entries, painter.layout.clone(), pointer);
    let state = window::State { painter, machine, canvas, scale, origin, size };
    Ok(window::Menu { state: RefCell::new(state), tree, done: Cell::new(None) })
}

/// Shows the menu over `owner` (which must be the foreground window for outside clicks to close it)
/// and returns when it is gone. Dismisses at once while another menu of this thread is open.
pub fn show(owner: HWND, cfg: &ConfigBundle, entries: &[Entry], anchor: Anchor, dark: bool) -> Outcome {
    if modal::is_open() {
        return Outcome::Dismissed;
    }
    // UI Automation calls into the window through COM on this thread
    let _com = ComGuard::new();
    let mut cursor = Default::default();
    // SAFETY: Plain cursor query.
    unsafe {
        let _ = GetCursorPos(&mut cursor);
    }
    let cursor: windows::Win32::Foundation::POINT = cursor;
    let run = || -> windows::core::Result<Outcome> {
        let menu = prepare(cfg, entries, anchor, dark, (cursor.x, cursor.y))?;
        let hwnd = window::create(owner, &cfg.app.menu_view.window_class, &menu)?;
        menu.tree.hwnd.set(hwnd.0 as isize);
        let outcome = modal::run(owner, hwnd, &menu);
        window::destroy(hwnd);
        Ok(outcome)
    };
    run().unwrap_or_else(|e| {
        crate::diagnostics::note(&format!("menu: {e}"));
        Outcome::Dismissed
    })
}

#[cfg(test)]
mod menu_tests;
#[cfg(test)]
mod pictures_tests;
#[cfg(test)]
mod window_tests;
