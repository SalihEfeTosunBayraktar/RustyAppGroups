//! The optional global shortcut key of a group (Q43), stored as text (`"Ctrl+Alt+1"`) under
//! `shortcut` in the unknown-field map, like sections: AppGroup ignores it and files without it
//! round-trip unchanged.

use serde_json::Value;

use super::group::Group;
use super::group_store::GroupStore;

pub const SHORTCUT_KEY: &str = "shortcut";

const F1: u16 = 0x70;
const F24: u16 = 0x87;
const NUM0: u16 = 0x60;
const NUM9: u16 = 0x69;
const NAMED: [(&str, u16); 16] = [
    ("Backspace", 0x08), ("Tab", 0x09), ("Enter", 0x0D), ("Pause", 0x13), ("Space", 0x20), ("PageUp", 0x21),
    ("PageDown", 0x22), ("End", 0x23), ("Home", 0x24), ("Left", 0x25), ("Up", 0x26), ("Right", 0x27),
    ("Down", 0x28), ("Insert", 0x2D), ("Delete", 0x2E), ("Esc", 0x1B),
];
/// Shift, Ctrl, Alt, the two Windows keys and their left/right variants are not keys of their own.
const MODIFIER_KEYS: [u16; 11] = [0x10, 0x11, 0x12, 0x5B, 0x5C, 0xA0, 0xA1, 0xA2, 0xA3, 0xA4, 0xA5];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Shortcut {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub win: bool,
    /// Windows virtual key code.
    pub vk: u16,
}

pub fn is_modifier_key(vk: u16) -> bool {
    MODIFIER_KEYS.contains(&vk)
}

fn key_name(vk: u16) -> String {
    match vk {
        0x30..=0x39 | 0x41..=0x5A => char::from(vk as u8).to_string(),
        F1..=F24 => format!("F{}", vk - F1 + 1),
        NUM0..=NUM9 => format!("Num{}", vk - NUM0),
        _ => NAMED.iter().find(|n| n.1 == vk).map_or_else(|| format!("VK{vk}"), |n| n.0.to_string()),
    }
}

fn key_code(name: &str) -> Option<u16> {
    if let [c] = name.as_bytes() {
        return c.is_ascii_alphanumeric().then(|| u16::from(c.to_ascii_uppercase()));
    }
    if let Some((_, vk)) = NAMED.iter().find(|n| n.0.eq_ignore_ascii_case(name)) {
        return Some(*vk);
    }
    let number = |prefix: &str| name.get(..prefix.len()).filter(|p| p.eq_ignore_ascii_case(prefix)).and_then(|_| name[prefix.len()..].parse::<u16>().ok());
    if let Some(vk) = number("VK") {
        return (1..=0xFE).contains(&vk).then_some(vk);
    }
    if let Some(n) = number("Num") {
        return (n <= 9).then(|| NUM0 + n);
    }
    number("F").filter(|n| (1..=24).contains(n)).map(|n| F1 + n - 1)
}

impl Shortcut {
    /// At least Ctrl, Alt or Win with a real key: anything less would take a normal key from every app.
    pub fn is_usable(&self) -> bool {
        (self.ctrl || self.alt || self.win) && self.vk != 0 && !is_modifier_key(self.vk)
    }

    pub fn parse(text: &str) -> Option<Self> {
        let mut parts: Vec<&str> = text.split('+').map(str::trim).collect();
        let mut s = Self { vk: key_code(parts.pop()?)?, ..Self::default() };
        for part in parts {
            match part.to_ascii_lowercase().as_str() {
                "ctrl" => s.ctrl = true,
                "alt" => s.alt = true,
                "shift" => s.shift = true,
                "win" => s.win = true,
                _ => return None,
            }
        }
        s.is_usable().then_some(s)
    }

    /// Modifiers in a fixed order, then `key` (the stored name, or a label for the keyboard layout).
    pub fn text_with(&self, key: &str) -> String {
        let mods = [(self.ctrl, "Ctrl"), (self.alt, "Alt"), (self.shift, "Shift"), (self.win, "Win")];
        let mut parts: Vec<&str> = mods.iter().filter(|m| m.0).map(|m| m.1).collect();
        parts.push(key);
        parts.join("+")
    }

    pub fn key_name(&self) -> String {
        key_name(self.vk)
    }
}

impl std::fmt::Display for Shortcut {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.text_with(&self.key_name()))
    }
}

impl Group {
    /// `None` when unset or unreadable.
    pub fn shortcut(&self) -> Option<Shortcut> {
        self.extra.get(SHORTCUT_KEY).and_then(Value::as_str).and_then(Shortcut::parse)
    }

    /// `None` removes the key.
    pub fn set_shortcut(&mut self, shortcut: Option<Shortcut>) {
        match shortcut {
            Some(s) => {
                self.extra.insert(SHORTCUT_KEY.to_string(), Value::from(s.to_string()));
            }
            None => {
                self.extra.shift_remove(SHORTCUT_KEY);
            }
        }
    }
}

impl GroupStore {
    /// Name of another group (not `except_id`) that already uses `shortcut`.
    pub fn shortcut_owner(&self, shortcut: Shortcut, except_id: Option<&str>) -> Option<&str> {
        let others = self.groups.iter().filter(|(id, _)| Some(id.as_str()) != except_id);
        others.filter(|(_, g)| g.shortcut() == Some(shortcut)).map(|(_, g)| g.group_name.as_str()).next()
    }
}
