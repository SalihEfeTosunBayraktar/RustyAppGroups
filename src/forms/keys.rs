//! Keyboard input of form windows: text editing in the focused box, Enter, Escape, paste.

use windows::Win32::Foundation::{HANDLE, HGLOBAL, WPARAM};
use windows::Win32::System::DataExchange::{CloseClipboard, GetClipboardData, OpenClipboard};
use windows::Win32::System::Memory::{GlobalLock, GlobalUnlock};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, VIRTUAL_KEY, VK_BACK, VK_CONTROL, VK_DELETE, VK_END, VK_ESCAPE, VK_F4, VK_HOME, VK_LEFT,
    VK_LWIN, VK_MENU, VK_RETURN, VK_RIGHT, VK_RWIN, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::WM_CHAR;

use super::frame::Frame;
use super::screen::Event;
use super::spec::Control;
use super::text_edit::EditKey;
use super::window_proc::FormCell;
use crate::model::{is_modifier_key, Shortcut};

const CF_UNICODETEXT: u32 = 13;
const PASTE_KEY: u16 = b'V' as u16;
const FIRST_PRINTABLE: u32 = 0x20;

/// Current text of the box with `id`.
fn text_of(frame: &Frame, id: u32) -> Option<String> {
    let (area, node, index) = frame.find(id)?;
    match super::frame::controls_of(frame.section(area).nodes.get(node)?)?.get(index)? {
        Control::Text { text, .. } => Some(text.clone()),
        _ => None,
    }
}

fn clipboard_text() -> Option<String> {
    // SAFETY: Clipboard opened and closed here; the locked buffer is a NUL-terminated UTF-16 string.
    unsafe {
        OpenClipboard(None).ok()?;
        let text = GetClipboardData(CF_UNICODETEXT).ok().and_then(|h: HANDLE| {
            let global = HGLOBAL(h.0);
            let ptr = GlobalLock(global) as *const u16;
            if ptr.is_null() {
                return None;
            }
            let len = (0..).take_while(|&i| *ptr.add(i) != 0).count();
            let s = String::from_utf16_lossy(std::slice::from_raw_parts(ptr, len));
            let _ = GlobalUnlock(global);
            Some(s)
        });
        let _ = CloseClipboard();
        text
    }
}

fn edit_key(vk: VIRTUAL_KEY) -> Option<EditKey> {
    Some(match vk {
        VK_LEFT => EditKey::Left,
        VK_RIGHT => EditKey::Right,
        VK_HOME => EditKey::Home,
        VK_END => EditKey::End,
        VK_BACK => EditKey::Backspace,
        VK_DELETE => EditKey::Delete,
        _ => return None,
    })
}

fn ctrl_down() -> bool {
    // SAFETY: Plain key state query.
    unsafe { GetKeyState(i32::from(VK_CONTROL.0)) < 0 }
}

fn down(key: VIRTUAL_KEY) -> bool {
    // SAFETY: Plain key state query.
    unsafe { GetKeyState(i32::from(key.0)) < 0 }
}

/// The pressed key with the modifiers held, for a screen that records a shortcut.
/// `None` for a modifier alone and for Alt+F4, which must keep closing the window.
pub fn recorded(vk: u16) -> Option<Shortcut> {
    let keys = Shortcut {
        ctrl: down(VK_CONTROL), alt: down(VK_MENU), shift: down(VK_SHIFT), win: down(VK_LWIN) || down(VK_RWIN), vk,
    };
    let close = keys.alt && !keys.ctrl && !keys.win && VIRTUAL_KEY(vk) == VK_F4;
    (!is_modifier_key(vk) && !close).then_some(keys)
}

pub fn on_key(cell: &FormCell, msg: u32, wparam: WPARAM) -> Option<Event> {
    let mut w = cell.try_borrow_mut().ok()?;
    let vk = VIRTUAL_KEY(wparam.0 as u16);
    if msg != WM_CHAR && vk == VK_ESCAPE {
        w.inter.text = None;
        return Some(Event::Escape);
    }
    let frame = w.frame();
    let mut focus = w.inter.text?;
    let text = text_of(&frame, focus.id)?;
    let changed = if msg == WM_CHAR {
        let ch = char::from_u32(wparam.0 as u32).filter(|_| wparam.0 as u32 >= FIRST_PRINTABLE)?;
        Some(focus.insert(&text, &ch.to_string()))
    } else if vk == VK_RETURN {
        return Some(Event::Submit { id: focus.id });
    } else if vk.0 == PASTE_KEY && ctrl_down() {
        clipboard_text().map(|clip| focus.insert(&text, &clip))
    } else {
        focus.key(&text, edit_key(vk)?)
    };
    w.inter.text = Some(focus);
    changed.map(|text| Event::Text { id: focus.id, text })
}
