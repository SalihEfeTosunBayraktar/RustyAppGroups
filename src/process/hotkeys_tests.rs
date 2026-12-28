use std::collections::HashMap;

use super::{is_free, HotkeyApi, Hotkeys, WindowHotkeys};
use crate::model::{Group, GroupStore, Shortcut};

/// Windows stand-in: `taken` belongs to another program.
#[derive(Default)]
struct Fake {
    live: HashMap<i32, Shortcut>,
    taken: Vec<Shortcut>,
}

impl HotkeyApi for Fake {
    fn register(&mut self, id: i32, s: Shortcut) -> bool {
        let free = !self.taken.contains(&s) && !self.live.values().any(|l| *l == s);
        if free {
            self.live.insert(id, s);
        }
        free
    }

    fn unregister(&mut self, id: i32) {
        self.live.remove(&id);
    }
}

fn store(groups: &[(&str, &str)]) -> GroupStore {
    let mut store = GroupStore::default();
    for (name, shortcut) in groups {
        let mut g = Group::named(name);
        g.set_shortcut(Shortcut::parse(shortcut));
        store.add(g);
    }
    store
}

#[test]
fn sync_replaces_the_registrations_and_reports_refused_ones() {
    let mut api = Fake { taken: vec![Shortcut::parse("Ctrl+Alt+2").unwrap()], ..Fake::default() };
    let mut keys = Hotkeys::default();
    keys.sync(&store(&[("A", "Ctrl+Alt+1"), ("B", "Ctrl+Alt+2"), ("None", ""), ("C", "Ctrl+Alt+1")]), &mut api);
    assert_eq!(api.live.len(), 1, "B is refused, C repeats A");
    let id = *api.live.keys().next().unwrap();
    assert_eq!(keys.group(id), Some("A"));
    assert_eq!(keys.refused(), [Shortcut::parse("Ctrl+Alt+2").unwrap()]);
    keys.sync(&store(&[("Renamed", "Ctrl+Alt+3")]), &mut api);
    assert_eq!(api.live.values().map(ToString::to_string).collect::<Vec<_>>(), ["Ctrl+Alt+3"]);
    assert!(keys.refused().is_empty());
    keys.release(&mut api);
    assert!(api.live.is_empty());
    assert_eq!(keys.group(id), None);
}

/// The real API with a combination nobody uses, released at once.
#[test]
fn windows_refuses_a_held_combination_until_it_is_released() {
    let unlikely = Shortcut::parse("Ctrl+Alt+Shift+Win+F24").unwrap();
    let mut api = WindowHotkeys(Default::default());
    if !api.register(1, unlikely) {
        return; // somebody else really holds it on this machine
    }
    let held = is_free(unlikely);
    api.unregister(1);
    assert!(!held, "taken while registered");
    assert!(is_free(unlikely), "free after release, and the probe leaves nothing behind");
    assert!(is_free(unlikely));
}
