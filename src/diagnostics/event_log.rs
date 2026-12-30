//! The app's last events, kept in memory only; they reach the disk just when a report is asked for.

use std::collections::VecDeque;
use std::path::Path;
use std::sync::Mutex;

use super::system::local_time;

const CAPACITY: usize = 200;
const MAX_LINE_CHARS: usize = 300;
/// Item types worth naming; anything else could be part of a private name.
const KNOWN_TYPES: [&str; 9] = ["exe", "lnk", "url", "bat", "cmd", "ps1", "msc", "com", "appref-ms"];
const OTHER_TYPE: &str = "other";

static RECENT: Mutex<VecDeque<String>> = Mutex::new(VecDeque::new());

/// Records one event (and prints it to a console, if any). Name items by `item_kind`, never by path.
pub fn note(text: &str) {
    eprintln!("{text}");
    let text: String = text.chars().take(MAX_LINE_CHARS).map(|c| if c.is_control() { ' ' } else { c }).collect();
    push(&mut RECENT.lock().unwrap_or_else(|p| p.into_inner()), format!("{} {text}", local_time().clock()));
}

fn push(recent: &mut VecDeque<String>, line: String) {
    if recent.len() == CAPACITY {
        recent.pop_front();
    }
    recent.push_back(line);
}

pub(super) fn recent_events() -> Vec<String> {
    RECENT.lock().unwrap_or_else(|p| p.into_inner()).iter().cloned().collect()
}

/// The type of an item without its name: `exe`, `lnk`, ... or `other`.
pub fn item_kind(path: &str) -> &'static str {
    let ext = Path::new(path).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    KNOWN_TYPES.into_iter().find(|k| *k == ext).unwrap_or(OTHER_TYPE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_last_events_are_kept() {
        let mut recent = VecDeque::new();
        (0..CAPACITY + 3).for_each(|i| push(&mut recent, i.to_string()));
        assert_eq!((recent.len(), recent[0].as_str()), (CAPACITY, "3"));
    }

    #[test]
    fn an_event_is_one_line_with_its_time() {
        note("q50 first\nsecond");
        let events = recent_events();
        let line = events.iter().find(|l| l.contains("q50 first second")).unwrap();
        assert_eq!(line.find(" q50"), Some("12:34:56.789".len()));
    }

    #[test]
    fn item_kinds_never_carry_a_name() {
        assert_eq!(item_kind(r"C:\Games\My Game.EXE"), "exe");
        assert_eq!(item_kind(r"C:\Users\ada.lovelace"), "other");
        assert_eq!(item_kind("shell:AppsFolder\\Vendor.App_x!App"), "other");
    }
}
