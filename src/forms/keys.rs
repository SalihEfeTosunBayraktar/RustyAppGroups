//! Keyboard input of form windows: text editing in the focused box, Enter, Escape, paste.

use windows::Win32::Foundation::{HANDLE, HGLOBAL, WPARAM};
use windows::Win32::System::DataExchange::{CloseClipboard, GetClipboardData, OpenClipboard};
use windows::Win32::System::Memory::{GlobalLock, GlobalUnlock};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, VIRTUAL_KEY, VK_BACK, VK_CONTROL, VK_DELETE, VK_END, VK_ESCAPE, VK_HOME, VK_LEFT, VK_RETURN, VK_RIGHT,
};
use windows::Win32::UI::WindowsAndMessaging::WM_CHAR;

use super::frame::Frame;
use super::screen::Event;
use super::spec::Control;
use super::text_edit::EditKey;
use super::window_proc::FormCell;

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
