//! Screen effects: menus and dialogs, drag-out, timers, requests, retitle, close.

use windows::Win32::Foundation::{HWND, LPARAM, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture;
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, SetTimer, SetWindowTextW, WM_CLOSE};

use super::screen::{Effect, Event};
use super::window_proc::FormCell;
use super::{native, ole, requests};
use crate::diagnostics::note;
use crate::launch::open_location;
use crate::menu;
use crate::popup::placement::IRect;

/// Shows the app's menu under the control `anchor`; returns the picked item, separators not counted.
fn control_menu(hwnd: HWND, cell: &FormCell, anchor: u32, items: &[menu::Entry]) -> Option<usize> {
    let (rect, cfg, dark) = {
        let w = cell.try_borrow().ok()?;
        let frame = w.frame();
        let (area, node, index) = frame.find(anchor)?;
        let rect = frame.section(area).boxes.get(node)?.controls.get(index)?.rect;
        let (scale, dy) = (w.scale(), frame.offset(area, w.inter.scroll));
        let mut top = POINT { x: (rect.left * scale) as i32, y: ((rect.top + dy) * scale) as i32 };
        let mut end = POINT { x: (rect.right * scale) as i32, y: ((rect.bottom + dy) * scale) as i32 };
        // SAFETY: Our own window and stack points.
        unsafe {
            let _ = ClientToScreen(hwnd, &mut top);
            let _ = ClientToScreen(hwnd, &mut end);
        }
        (IRect { left: top.x, top: top.y, right: end.x, bottom: end.y }, w.cfg.clone(), w.dark)
    };
    match menu::show(hwnd, &cfg, items, menu::Anchor::Below(rect), dark) {
        menu::Outcome::Picked(row) => Some(items.iter().take(row).flatten().count()),
        _ => None,
    }
}

/// Runs one effect; modal ones may produce a follow-up event.
pub fn run_effect(hwnd: HWND, cell: &FormCell, effect: Effect) -> Option<Event> {
    match effect {
        Effect::Menu { .. } | Effect::OpenFiles { .. } | Effect::SaveFile { .. } | Effect::Confirm { .. } | Effect::Message { .. } | Effect::DragOut(_) => modal(hwnd, cell, effect),
        other => {
            simple(hwnd, cell, other);
            None
        }
    }
}

fn modal(hwnd: HWND, cell: &FormCell, effect: Effect) -> Option<Event> {
    match effect {
        Effect::Menu { tag, anchor, items } => {
            control_menu(hwnd, cell, anchor, &items).map(|pick| Event::Menu { tag, pick })
        }
        Effect::OpenFiles { tag, filter, multi, folders } => {
            let paths = native::open_files(hwnd, &filter, multi, folders);
            (!paths.is_empty()).then_some(Event::Files { tag, paths })
        }
        Effect::SaveFile { tag, filter, name } => native::save_file(hwnd, &filter, &name).map(|path| Event::SaveTo { tag, path }),
        Effect::Confirm { tag, title, body } => Some(Event::Confirm { tag, yes: native::confirm(hwnd, &title, &body) }),
        Effect::Message { title, body } => {
            native::message(hwnd, &title, &body);
            None
        }
        Effect::DragOut(path) => {
            // SAFETY: Ends our capture before the OLE modal loop takes the mouse.
            unsafe {
                let _ = ReleaseCapture();
            }
            ole::drag_out(&path);
            None
        }
        _ => None,
    }
}

fn simple(hwnd: HWND, cell: &FormCell, effect: Effect) {
    match effect {
        Effect::Timer { id, ms } => {
            // SAFETY: Timer on our own window; WM_TIMER kills it again.
            unsafe { SetTimer(hwnd, id as usize, ms, None) };
        }
        Effect::OpenPath(target) => {
            native::open_path(&target);
        }
        Effect::ShowInFolder(path) => {
            if let Err(e) = open_location(&cell.borrow().cfg.app.launch, &path.to_string_lossy()) {
                note(&format!("show in folder: {e}"));
            }
        }
        Effect::Request(request) => {
            requests::push(request);
        }
        Effect::ReloadImages => {
            if let Ok(mut w) = cell.try_borrow_mut() {
                w.reload_images();
            }
        }
        Effect::Retitle => {
            let Ok(title) = cell.try_borrow().map(|w| w.screen.title()) else { return };
            let wide: Vec<u16> = title.encode_utf16().chain(std::iter::once(0)).collect();
            // SAFETY: NUL-terminated title for our own window.
            unsafe {
                let _ = SetWindowTextW(hwnd, windows::core::PCWSTR(wide.as_ptr()));
            }
        }
        Effect::Close => {
            // Deferred: destroying now would free the state while it is still borrowed up the stack
            // SAFETY: Posting to our own window.
            unsafe {
                let _ = PostMessageW(hwnd, WM_CLOSE, WPARAM(0), LPARAM(0));
            }
        }
        _ => {}
    }
}
