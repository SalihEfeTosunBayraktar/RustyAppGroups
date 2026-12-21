//! OLE drag and drop: the editor's drop target (files, Start menu and `shell:AppsFolder` items)
//! and dragging a group shortcut out of the main window (shell data object, Link effect).

use std::path::Path;
use std::sync::mpsc::Sender;

use windows::core::{implement, HRESULT, PCWSTR};
use windows::Win32::Foundation::{BOOL, DRAGDROP_S_CANCEL, DRAGDROP_S_DROP, DRAGDROP_S_USEDEFAULTCURSORS, HWND, LPARAM, POINTL, S_OK, WPARAM};
use windows::Win32::System::Com::{CoTaskMemFree, IDataObject};
use windows::Win32::System::Ole::{
    DoDragDrop, IDropSource, IDropSource_Impl, IDropTarget, IDropTarget_Impl, RegisterDragDrop, RevokeDragDrop,
    DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_LINK, DROPEFFECT_NONE,
};
use windows::Win32::System::SystemServices::{MK_LBUTTON, MODIFIERKEYS_FLAGS};
use windows::Win32::UI::Shell::{
    BHID_DataObject, IShellItem, IShellItemArray, SHCreateItemFromParsingName, SHCreateShellItemArrayFromDataObject,
    SIGDN, SIGDN_DESKTOPABSOLUTEPARSING, SIGDN_FILESYSPATH, SIGDN_NORMALDISPLAY, SIGDN_PARENTRELATIVEPARSING,
};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

use crate::group_ops::drop_items::Dropped;

/// Parsing-name prefix of items inside the Applications virtual folder (`shell:AppsFolder`).
const APPS_FOLDER_CLSID: &str = "::{4234D49B-0245-4DF3-B780-3893943456E1}";

fn name_of(item: &IShellItem, kind: SIGDN) -> Option<String> {
    // SAFETY: The returned string is copied and then freed with CoTaskMemFree.
    unsafe {
        let raw = item.GetDisplayName(kind).ok()?;
        let text = raw.to_string().ok();
        CoTaskMemFree(Some(raw.0 as *const _));
        text
    }
}

fn classify(item: &IShellItem) -> Option<Dropped> {
    if let Some(path) = name_of(item, SIGDN_FILESYSPATH) {
        return Some(Dropped::File(path.into()));
    }
    let absolute = name_of(item, SIGDN_DESKTOPABSOLUTEPARSING)?;
    if !absolute.to_uppercase().starts_with(APPS_FOLDER_CLSID) {
        return None;
    }
    let aumid = name_of(item, SIGDN_PARENTRELATIVEPARSING)?;
    let name = name_of(item, SIGDN_NORMALDISPLAY).unwrap_or_else(|| aumid.clone());
    Some(Dropped::App { aumid, name })
}

fn shell_items(data: &IDataObject) -> Option<IShellItemArray> {
    // SAFETY: Wraps a live data object.
    unsafe { SHCreateShellItemArrayFromDataObject(data).ok() }
}

/// Files and apps carried by a data object (CF_HDROP or CFSTR_SHELLIDLIST).
pub fn dropped_items(data: &IDataObject) -> Vec<Dropped> {
    let Some(array) = shell_items(data) else { return Vec::new() };
    // SAFETY: Index loop within GetCount.
    let count = unsafe { array.GetCount().unwrap_or(0) };
    (0..count).filter_map(|i| unsafe { array.GetItemAt(i).ok() }).filter_map(|item| classify(&item)).collect()
}

#[implement(IDropTarget)]
pub struct DropTarget {
    hwnd: isize,
    msg: u32,
    tx: Sender<Vec<Dropped>>,
}

fn set_effect(effect: *mut DROPEFFECT, value: DROPEFFECT) {
    if !effect.is_null() {
        // SAFETY: OLE passes a valid out-pointer.
        unsafe { *effect = value };
    }
}

impl IDropTarget_Impl for DropTarget_Impl {
    fn DragEnter(&self, data: Option<&IDataObject>, _keys: MODIFIERKEYS_FLAGS, _pt: &POINTL, effect: *mut DROPEFFECT) -> windows::core::Result<()> {
        let ok = data.and_then(shell_items).is_some();
        set_effect(effect, if ok { DROPEFFECT_COPY } else { DROPEFFECT_NONE });
        Ok(())
    }

    fn DragOver(&self, _keys: MODIFIERKEYS_FLAGS, _pt: &POINTL, effect: *mut DROPEFFECT) -> windows::core::Result<()> {
        set_effect(effect, DROPEFFECT_COPY);
        Ok(())
    }

    fn DragLeave(&self) -> windows::core::Result<()> {
        Ok(())
    }

    fn Drop(&self, data: Option<&IDataObject>, _keys: MODIFIERKEYS_FLAGS, _pt: &POINTL, effect: *mut DROPEFFECT) -> windows::core::Result<()> {
        let items = data.map(dropped_items).unwrap_or_default();
        set_effect(effect, if items.is_empty() { DROPEFFECT_NONE } else { DROPEFFECT_COPY });
        if !items.is_empty() && self.tx.send(items).is_ok() {
            // SAFETY: Posting to the window that registered this target.
            unsafe {
                let _ = PostMessageW(HWND(self.hwnd as *mut _), self.msg, WPARAM(0), LPARAM(0));
            }
        }
        Ok(())
    }
}

/// Registers `hwnd` as a drop target; results arrive through `tx` with `msg` posted. OLE must be initialised.
pub fn register(hwnd: HWND, msg: u32, tx: Sender<Vec<Dropped>>) -> bool {
    let target: IDropTarget = DropTarget { hwnd: hwnd.0 as isize, msg, tx }.into();
    // SAFETY: Our own window; OLE keeps a reference until RevokeDragDrop.
    unsafe { RegisterDragDrop(hwnd, &target).is_ok() }
}

pub fn revoke(hwnd: HWND) {
    // SAFETY: Harmless when the window was never registered.
    unsafe {
        let _ = RevokeDragDrop(hwnd);
    }
}

#[implement(IDropSource)]
struct DropSource;

impl IDropSource_Impl for DropSource_Impl {
    fn QueryContinueDrag(&self, escape: BOOL, keys: MODIFIERKEYS_FLAGS) -> HRESULT {
        if escape.as_bool() {
            DRAGDROP_S_CANCEL
        } else if keys.0 & MK_LBUTTON.0 == 0 {
            DRAGDROP_S_DROP
        } else {
            S_OK
        }
    }

    fn GiveFeedback(&self, _effect: DROPEFFECT) -> HRESULT {
        DRAGDROP_S_USEDEFAULTCURSORS
    }
}

/// Drags `path` out (taskbar, desktop, the editor) with the shell's own data object. Modal until drop.
pub fn drag_out(path: &Path) -> bool {
    let wide: Vec<u16> = path.to_string_lossy().encode_utf16().chain(std::iter::once(0)).collect();
    // SAFETY: Shell item and data object are local; DoDragDrop runs its own modal loop on this thread.
    unsafe {
        let Ok(item) = SHCreateItemFromParsingName::<_, _, IShellItem>(PCWSTR(wide.as_ptr()), None) else { return false };
        let Ok(data) = item.BindToHandler::<_, IDataObject>(None, &BHID_DataObject) else { return false };
        let source: IDropSource = DropSource.into();
        let mut effect = DROPEFFECT_NONE;
        DoDragDrop(&data, &source, DROPEFFECT_LINK | DROPEFFECT_COPY, &mut effect) == DRAGDROP_S_DROP
    }
}
