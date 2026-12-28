//! Keyboard of an open popup (Q42): feeds `search` and applies what it decides.

use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_SHIFT, VIRTUAL_KEY, VK_BACK, VK_DOWN, VK_ESCAPE, VK_LEFT, VK_RETURN, VK_RIGHT, VK_UP};

use super::actions::{post, Action};
use super::search::{filtered_layout, matches, Dir, Key, Outcome};
use super::window_state::PopupWindow;

/// The keys that are not text; `WM_CHAR` delivers the text itself.
pub(super) fn virtual_key(code: usize) -> Option<Key> {
    let code = VIRTUAL_KEY(u16::try_from(code).ok()?);
    Some(match code {
        VK_BACK => Key::Backspace,
        VK_ESCAPE => Key::Escape,
        VK_RETURN => Key::Enter,
        VK_LEFT => Key::Arrow(Dir::Left),
        VK_RIGHT => Key::Arrow(Dir::Right),
        VK_UP => Key::Arrow(Dir::Up),
        VK_DOWN => Key::Arrow(Dir::Down),
        _ => return None,
    })
}

impl PopupWindow {
    pub(super) fn on_key(&mut self, key: Key) {
        // A running drag owns the item order until the button is released
        if self.drag.is_some_and(|d| d.active) && key != Key::Escape {
            return;
        }
        // Esc on an empty field brings the name back before it closes the popup
        if key == Key::Escape && self.search.query.is_empty() && self.field.is_open() {
            return self.close_field();
        }
        let outcome = self.search.press(key, &self.layout.cells);
        // Text, or any key while the field is open, keeps the field
        if !self.search.query.is_empty() || self.field.is_open() {
            self.open_field();
        }
        match outcome {
            Outcome::Nothing => {}
            Outcome::Redraw => {
                self.scroll_to_selected();
                self.invalidate();
            }
            Outcome::Relayout => self.apply_search(),
            Outcome::Activate(index) => {
                // SAFETY: Plain key state query.
                let shift = unsafe { GetKeyState(i32::from(VK_SHIFT.0)) } < 0;
                self.activate(index, shift);
            }
            Outcome::Close => post(Action::Close),
        }
    }

    fn apply_search(&mut self) {
        let visible: Vec<bool> = self.slots.iter().map(|s| matches(&s.item.title, &self.search.query)).collect();
        let app = &self.shared.cfg.app;
        let size = (self.layout.width, self.layout.height);
        self.layout = filtered_layout(&self.spec, &app.popup, &app.popup_view, size, &visible);
        (self.drag, self.pressed, self.hover, self.scroll) = (None, None, None, 0.0);
        if !self.search.query.is_empty() {
            self.search.select_first(&self.layout.cells);
        }
        self.scroll_to_selected();
        self.hover_changed();
        self.invalidate();
    }

    fn scroll_to_selected(&mut self) {
        let Some(cell) = self.search.selected.and_then(|i| self.layout.cells.get(i)) else { return };
        let view = self.layout.viewport;
        let lowest = cell.button.top - view.top;
        let highest = cell.button.bottom - view.bottom;
        self.scroll = self.scroll.max(highest).min(lowest).clamp(0.0, self.layout.max_scroll);
    }
}
