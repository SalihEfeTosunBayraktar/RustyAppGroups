//! The "Shortcut key" row of the editor (Q43): records the next key combination and checks it.

use windows::Win32::UI::Input::KeyboardAndMouse::{MapVirtualKeyW, VK_BACK, VK_DELETE, VK_ESCAPE, MAPVK_VK_TO_CHAR};

use super::screen::EditorScreen;
use super::*;
use crate::forms::{AppRequest, Card, Control, Effect, Glyph, Node};
use crate::model::{GroupStore, Shortcut};

/// What the row is doing.
#[derive(Debug)]
pub(super) struct ShortcutRow {
    pub recording: bool,
    /// Why the last combination was refused.
    pub problem: Option<String>,
    /// Whether Windows would give us the combination now.
    pub is_free: fn(Shortcut) -> bool,
}

impl Default for ShortcutRow {
    fn default() -> Self {
        Self { recording: false, problem: None, is_free: crate::process::hotkeys::is_free }
    }
}

/// The stored text, with punctuation keys named after what they print on this keyboard.
pub(super) fn label(s: Shortcut) -> String {
    let name = s.key_name();
    // SAFETY: Plain keyboard layout query.
    let printed = char::from_u32(unsafe { MapVirtualKeyW(u32::from(s.vk), MAPVK_VK_TO_CHAR) }).filter(|c| !c.is_control() && !c.is_whitespace());
    match printed {
        Some(c) if name.starts_with("VK") => s.text_with(&c.to_string()),
        _ => s.text_with(&name),
    }
}

impl EditorScreen {
    /// Says so when the resident could not register this group's key.
    pub fn with_refused_shortcuts(mut self, refused: &[Shortcut]) -> Self {
        if let Some(s) = self.group.shortcut().filter(|s| refused.contains(s)) {
            self.shortcut.problem = Some(self.locale.format("editor.shortcut_refused", &[("keys", &label(s))]));
        }
        self
    }

    pub(super) fn shortcut_nodes(&self) -> Vec<Node> {
        let current = self.group.shortcut();
        let text = match current {
            _ if self.shortcut.recording => self.t("editor.shortcut_press"),
            Some(s) => label(s),
            None => self.t("editor.shortcut_none"),
        };
        let mut controls = vec![Control::Button { id: ID_SHORTCUT, label: text, primary: self.shortcut.recording, enabled: true }];
        if current.is_some() {
            controls.push(Control::IconButton { id: ID_SHORTCUT_CLEAR, glyph: Glyph::Close });
        }
        let card = Card { title: self.t("editor.shortcut"), desc: self.t("editor.shortcut_desc"), controls, ..Card::default() };
        let mut nodes = vec![Node::Card(card)];
        if let Some(problem) = &self.shortcut.problem {
            nodes.push(Node::Note { text: problem.clone(), error: true });
        }
        if self.shortcut.recording {
            nodes.push(Node::Note { text: self.t("editor.shortcut_hint"), error: false });
            nodes.push(Node::Note { text: self.t("editor.shortcut_silent"), error: false });
        }
        nodes
    }

    pub(super) fn start_recording(&mut self) -> Vec<Effect> {
        (self.shortcut.recording, self.shortcut.problem) = (true, None);
        vec![Effect::Request(AppRequest::PauseHotkeys(true))]
    }

    /// Ends a recording, keeping whatever is set.
    pub(super) fn stop_recording(&mut self) -> Vec<Effect> {
        if !std::mem::take(&mut self.shortcut.recording) {
            return Vec::new();
        }
        self.shortcut.problem = None;
        vec![Effect::Request(AppRequest::PauseHotkeys(false))]
    }

    pub(super) fn clear_shortcut(&mut self) -> Vec<Effect> {
        self.group.set_shortcut(None);
        self.shortcut.problem = None;
        self.stop_recording()
    }

    /// Why `keys` cannot be used, if it cannot.
    fn refusal(&self, keys: Shortcut) -> Option<String> {
        if !keys.is_usable() {
            return Some(self.t("editor.shortcut_needs_modifier"));
        }
        let store = GroupStore::load(&self.ctx.paths.groups_file()).unwrap_or_default();
        let text = label(keys);
        if let Some(name) = store.shortcut_owner(keys, self.id.as_deref()) {
            return Some(self.locale.format("editor.shortcut_used", &[("name", name), ("keys", &text)]));
        }
        (!(self.shortcut.is_free)(keys)).then(|| self.locale.format("editor.shortcut_refused", &[("keys", &text)]))
    }

    pub(super) fn record(&mut self, keys: Shortcut) -> Vec<Effect> {
        if !self.shortcut.recording {
            return Vec::new();
        }
        if !(keys.ctrl || keys.alt || keys.win || keys.shift) {
            if keys.vk == VK_ESCAPE.0 {
                return self.stop_recording();
            }
            if keys.vk == VK_BACK.0 || keys.vk == VK_DELETE.0 {
                return self.clear_shortcut();
            }
        }
        match self.refusal(keys) {
            Some(problem) => {
                self.shortcut.problem = Some(problem);
                Vec::new()
            }
            None => {
                self.group.set_shortcut(Some(keys));
                self.stop_recording()
            }
        }
    }
}
