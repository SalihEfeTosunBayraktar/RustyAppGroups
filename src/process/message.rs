//! Wire format of the commands forwarded to the resident instance via `WM_COPYDATA`.

use crate::config::IpcConfig;

/// Screen position of the click that triggered a popup request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClickPoint {
    pub x: i32,
    pub y: i32,
}

/// A request for the resident instance.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    Popup { group: String, at: ClickPoint },
    ShowEdit { id: String },
    ShowMain,
}

impl Message {
    /// `Name|x,y`, `__SHOW_EDIT__|<id>` or `__SHOW_MAIN__`.
    pub fn encode(&self, ipc: &IpcConfig) -> String {
        match self {
            Message::Popup { group, at } => {
                format!("{group}{}{}{}{}", ipc.payload_separator, at.x, ipc.coord_separator, at.y)
            }
            Message::ShowEdit { id } => format!("{}{}{id}", ipc.show_edit_token, ipc.payload_separator),
            Message::ShowMain => ipc.show_main_token.clone(),
        }
    }

    /// Parses a payload; `None` for anything malformed.
    pub fn decode(text: &str, ipc: &IpcConfig) -> Option<Self> {
        let text = text.trim_end_matches('\0');
        if text == ipc.show_main_token {
            return Some(Message::ShowMain);
        }
        let (head, tail) = text.rsplit_once(ipc.payload_separator.as_str())?;
        if head == ipc.show_edit_token {
            return (!tail.is_empty()).then(|| Message::ShowEdit { id: tail.to_string() });
        }
        let (x, y) = tail.split_once(ipc.coord_separator.as_str())?;
        let at = ClickPoint { x: x.trim().parse().ok()?, y: y.trim().parse().ok()? };
        (!head.is_empty()).then(|| Message::Popup { group: head.to_string(), at })
    }
}

/// UTF-16 payload with a trailing NUL, as AppGroup sends it.
pub fn to_utf16(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(test)]
#[path = "message_tests.rs"]
mod message_tests;
