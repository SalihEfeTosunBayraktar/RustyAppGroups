//! Global shortcut keys of the groups (Q43): `RegisterHotKey` on the resident window. They exist
//! only while the resident runs.

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, UnregisterHotKey, HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, MOD_WIN,
};

use crate::model::{GroupStore, Shortcut};

/// First hot key id; ids only need to be unique for our own window.
const FIRST_ID: i32 = 0x4750;
/// Id of the short-lived registration that only asks whether a combination is free.
const PROBE_ID: i32 = 0x474F;

pub trait HotkeyApi {
    /// False when Windows refuses (another program holds the combination).
    fn register(&mut self, id: i32, shortcut: Shortcut) -> bool;
    fn unregister(&mut self, id: i32);
}

fn modifiers(s: Shortcut) -> HOT_KEY_MODIFIERS {
    let flags = [(s.ctrl, MOD_CONTROL), (s.alt, MOD_ALT), (s.shift, MOD_SHIFT), (s.win, MOD_WIN)];
    flags.iter().filter(|f| f.0).fold(MOD_NOREPEAT, |all, f| all | f.1)
}

/// The real API; hot keys of the window `.0` (null: of the calling thread).
pub struct WindowHotkeys(pub HWND);

impl HotkeyApi for WindowHotkeys {
    fn register(&mut self, id: i32, shortcut: Shortcut) -> bool {
        // SAFETY: Our own window or thread; the pair is released by `unregister`.
        unsafe { RegisterHotKey(self.0, id, modifiers(shortcut), u32::from(shortcut.vk)) }.is_ok()
    }

    fn unregister(&mut self, id: i32) {
        // SAFETY: An id registered by `register`; failure means it is already gone.
        unsafe {
            let _ = UnregisterHotKey(self.0, id);
        }
    }
}

/// Whether the combination can be taken right now (registered and released at once).
pub fn is_free(shortcut: Shortcut) -> bool {
    let mut api = WindowHotkeys(HWND::default());
    let free = api.register(PROBE_ID, shortcut);
    if free {
        api.unregister(PROBE_ID);
    }
    free
}

/// What is registered now.
#[derive(Debug, Default)]
pub struct Hotkeys {
    held: Vec<(i32, String)>,
    refused: Vec<Shortcut>,
}

impl Hotkeys {
    pub fn release(&mut self, api: &mut impl HotkeyApi) {
        self.held.drain(..).for_each(|(id, _)| api.unregister(id));
    }

    /// Replaces every registration with those of `store`. A combination two groups share (a hand
    /// edited file) goes to the first.
    pub fn sync(&mut self, store: &GroupStore, api: &mut impl HotkeyApi) {
        self.release(api);
        self.refused.clear();
        let mut seen: Vec<Shortcut> = Vec::new();
        for group in store.groups.values() {
            let Some(shortcut) = group.shortcut().filter(|s| !seen.contains(s)) else { continue };
            let id = FIRST_ID + seen.len() as i32;
            seen.push(shortcut);
            if api.register(id, shortcut) {
                self.held.push((id, group.group_name.clone()));
            } else {
                self.refused.push(shortcut);
            }
        }
    }

    /// The group whose key was pressed.
    pub fn group(&self, id: i32) -> Option<&str> {
        self.held.iter().find(|h| h.0 == id).map(|h| h.1.as_str())
    }

    /// Combinations another program held at the last `sync`.
    pub fn refused(&self) -> &[Shortcut] {
        &self.refused
    }
}

#[cfg(test)]
#[path = "hotkeys_tests.rs"]
mod hotkeys_tests;
