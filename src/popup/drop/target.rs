//! The popup as an OLE drop target. Its methods run on the popup's thread.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Weak;

use windows::core::implement;
use windows::Win32::Foundation::{HWND, POINTL};
use windows::Win32::System::Com::IDataObject;
use windows::Win32::System::Ole::{
    IDropTarget, IDropTarget_Impl, OleInitialize, RegisterDragDrop, RevokeDragDrop, DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_LINK,
    DROPEFFECT_NONE,
};
use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;

use crate::forms::ole::dropped_items;
use crate::group_ops::drop_items::Dropped;
use crate::popup::window_state::PopupWindow;

/// Only real files and folders, and all of them or none.
fn files_of(data: Option<&IDataObject>) -> Vec<PathBuf> {
    let items = data.map(dropped_items).unwrap_or_default();
    let files: Vec<PathBuf> = items
        .iter()
        .filter_map(|i| match i {
            Dropped::File(p) => Some(p.clone()),
            Dropped::App { .. } => None,
        })
        .collect();
    if files.len() == items.len() {
        files
    } else {
        Vec::new()
    }
}

#[implement(IDropTarget)]
struct PopupTarget {
    window: Weak<RefCell<PopupWindow>>,
}

impl PopupTarget {
    fn with<R>(&self, f: impl FnOnce(&mut PopupWindow) -> R) -> Option<R> {
        let cell = self.window.upgrade()?;
        let mut window = cell.try_borrow_mut().ok()?;
        Some(f(&mut window))
    }
}

/// The answer to the source: copy or link, whichever it offers. Never move: that would let it
/// delete the files.
fn answer(effect: *mut DROPEFFECT, accept: bool) {
    // SAFETY: OLE passes a valid in/out pointer holding what the source allows.
    let Some(effect) = (unsafe { effect.as_mut() }) else { return };
    let offered = *effect;
    *effect = match accept {
        true if offered.0 & DROPEFFECT_COPY.0 != 0 => DROPEFFECT_COPY,
        true if offered.0 & DROPEFFECT_LINK.0 != 0 => DROPEFFECT_LINK,
        _ => DROPEFFECT_NONE,
    };
}

impl IDropTarget_Impl for PopupTarget_Impl {
    fn DragEnter(&self, data: Option<&IDataObject>, _keys: MODIFIERKEYS_FLAGS, pt: &POINTL, effect: *mut DROPEFFECT) -> windows::core::Result<()> {
        let files = files_of(data);
        let accept = self.with(|w| {
            w.drag_enter(files);
            w.drag_over((pt.x, pt.y))
        });
        answer(effect, accept.unwrap_or(false));
        Ok(())
    }

    fn DragOver(&self, _keys: MODIFIERKEYS_FLAGS, pt: &POINTL, effect: *mut DROPEFFECT) -> windows::core::Result<()> {
        answer(effect, self.with(|w| w.drag_over((pt.x, pt.y))).unwrap_or(false));
        Ok(())
    }

    fn DragLeave(&self) -> windows::core::Result<()> {
        self.with(PopupWindow::drag_leave);
        Ok(())
    }

    fn Drop(&self, _data: Option<&IDataObject>, _keys: MODIFIERKEYS_FLAGS, pt: &POINTL, effect: *mut DROPEFFECT) -> windows::core::Result<()> {
        answer(effect, self.with(|w| w.drag_drop((pt.x, pt.y))).unwrap_or(false));
        Ok(())
    }
}

/// Makes `hwnd` accept files. The thread stays OLE-initialised.
pub fn register(hwnd: HWND, window: Weak<RefCell<PopupWindow>>) -> bool {
    let target: IDropTarget = PopupTarget { window }.into();
    // SAFETY: Our own window on this thread; OLE keeps a reference until `revoke`.
    unsafe {
        let _ = OleInitialize(None);
        RegisterDragDrop(hwnd, &target).is_ok()
    }
}

pub fn revoke(hwnd: HWND) {
    // SAFETY: Harmless when the window was never registered.
    unsafe {
        let _ = RevokeDragDrop(hwnd);
    }
}
