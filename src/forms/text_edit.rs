//! Single-line text editing on char indices (the screen owns the text; this owns the caret).

use super::spec::Id;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextFocus {
    pub id: Id,
    pub caret: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditKey {
    Left,
    Right,
    Home,
    End,
    Backspace,
    Delete,
}

fn byte_at(text: &str, chars: usize) -> usize {
    text.char_indices().nth(chars).map_or(text.len(), |(i, _)| i)
}

impl TextFocus {
    pub fn at_end(id: Id, text: &str) -> Self {
        Self { id, caret: text.chars().count() }
    }

    fn clamp(&mut self, text: &str) {
        self.caret = self.caret.min(text.chars().count());
    }

    /// Inserts `s` (control characters removed) at the caret; returns the new text.
    pub fn insert(&mut self, text: &str, s: &str) -> String {
        self.clamp(text);
        let clean: String = s.chars().filter(|c| !c.is_control()).collect();
        let at = byte_at(text, self.caret);
        self.caret += clean.chars().count();
        format!("{}{}{}", &text[..at], clean, &text[at..])
    }

    /// Applies an editing key; returns the new text when it changed.
    pub fn key(&mut self, text: &str, key: EditKey) -> Option<String> {
        self.clamp(text);
        let len = text.chars().count();
        match key {
            EditKey::Left => self.caret = self.caret.saturating_sub(1),
            EditKey::Right => self.caret = (self.caret + 1).min(len),
            EditKey::Home => self.caret = 0,
            EditKey::End => self.caret = len,
            EditKey::Backspace if self.caret > 0 => {
                let (a, b) = (byte_at(text, self.caret - 1), byte_at(text, self.caret));
                self.caret -= 1;
                return Some(format!("{}{}", &text[..a], &text[b..]));
            }
            EditKey::Delete if self.caret < len => {
                let (a, b) = (byte_at(text, self.caret), byte_at(text, self.caret + 1));
                return Some(format!("{}{}", &text[..a], &text[b..]));
            }
            _ => {}
        }
        None
    }
}
