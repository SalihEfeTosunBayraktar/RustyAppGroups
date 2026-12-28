//! Dispatches forwarded requests to the windows that will implement them (Q4/Q5).

use super::message::{ClickPoint, Message};

pub trait PopupHost {
    fn show_popup(&mut self, group: &str, at: ClickPoint);
    /// Opened by a shortcut key: there is no click to place it at.
    fn show_popup_centered(&mut self, _group: &str) {}
}

pub trait MainHost {
    fn show_main(&mut self);
}

pub trait EditorHost {
    fn show_editor(&mut self, group_id: &str);
}

/// Owns the three hosts and routes each message to the right one.
pub struct Router<P, M, E> {
    pub popup: P,
    pub main: M,
    pub editor: E,
}

impl<P: PopupHost, M: MainHost, E: EditorHost> Router<P, M, E> {
    pub fn new(popup: P, main: M, editor: E) -> Self {
        Self { popup, main, editor }
    }

    pub fn dispatch(&mut self, message: &Message) {
        match message {
            Message::Popup { group, at } => self.popup.show_popup(group, *at),
            Message::ShowEdit { id } => self.editor.show_editor(id),
            Message::ShowMain => self.main.show_main(),
        }
    }
}

/// Placeholder host that only logs; replaced by the real windows in Q4/Q5.
#[derive(Debug, Default)]
pub struct LogHost;

impl PopupHost for LogHost {
    fn show_popup(&mut self, group: &str, at: ClickPoint) {
        eprintln!("popup requested: {group} at {},{}", at.x, at.y);
    }
}

impl MainHost for LogHost {
    fn show_main(&mut self) {
        eprintln!("main window requested");
    }
}

impl EditorHost for LogHost {
    fn show_editor(&mut self, group_id: &str) {
        eprintln!("editor requested: {group_id}");
    }
}

#[cfg(test)]
#[path = "router_tests.rs"]
mod router_tests;
