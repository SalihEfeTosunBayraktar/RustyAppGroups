//! The popup window procedure with keys and activation, on a hidden window (tests/out/q42_*.png).

use windows::Win32::UI::Input::KeyboardAndMouse::{GetFocus, VK_BACK, VK_DOWN, VK_ESCAPE, VK_RETURN, VK_RIGHT};
use windows::Win32::UI::WindowsAndMessaging::{WA_ACTIVE, WM_ACTIVATE, WM_CHAR, WM_KEYDOWN};

use super::actions::{next, Action};
use super::sections::plan;
use super::spec::{HeaderPos, LabelMode, PopupSpec};
use super::test_window::{TestPopup, DEMO};
use crate::model::{Group, PathData};

fn spec(header: bool) -> PopupSpec {
    let header = header.then_some(HeaderPos::Top);
    PopupSpec { title: "Development".into(), items: 0, columns: 3, header, card: header.is_some(), labels: LabelMode::Bottom, label_size: 12.0, sections: None }
}

fn actions() -> Vec<Action> {
    std::iter::from_fn(next).collect()
}

fn type_text(popup: &TestPopup, text: &str) {
    text.encode_utf16().for_each(|c| popup.send(WM_CHAR, usize::from(c), 0));
}

#[test]
fn activation_gives_the_popup_the_keyboard_focus() {
    let popup = TestPopup::new(spec(true), &DEMO);
    actions();
    popup.send(WM_ACTIVATE, WA_ACTIVE as usize, 0);
    // SAFETY: Plain focus query of this thread.
    assert_eq!(unsafe { GetFocus() }, popup.hwnd);
    assert!(actions().contains(&Action::Activated { token: 1 }));
}

#[test]
fn keys_filter_select_start_and_close() {
    let popup = TestPopup::new(spec(true), &DEMO);
    actions();
    popup.send(WM_KEYDOWN, usize::from(VK_RIGHT.0), 0);
    popup.send(WM_KEYDOWN, usize::from(VK_RIGHT.0), 0);
    popup.send(WM_KEYDOWN, usize::from(VK_RETURN.0), 0);
    assert!(actions().contains(&Action::ItemClick { token: 1, index: 1 }), "Enter without a search");
    type_text(&popup, "ma");
    assert_eq!(popup.cell.borrow().search.selected, Some(6), "Char Map is the only match");
    popup.send(WM_KEYDOWN, usize::from(VK_RETURN.0), 0);
    assert!(actions().contains(&Action::ItemClick { token: 1, index: 6 }));
    popup.send(WM_KEYDOWN, usize::from(VK_BACK.0), 0);
    popup.send(WM_CHAR, 8, 0);
    assert_eq!(popup.cell.borrow().search.query, "m", "the backspace character is not typed");
    popup.send(WM_KEYDOWN, usize::from(VK_ESCAPE.0), 0);
    assert!(popup.cell.borrow().search.query.is_empty() && !actions().contains(&Action::Close), "the first Esc clears");
    assert!(popup.cell.borrow().field.is_open());
    popup.send(WM_KEYDOWN, usize::from(VK_ESCAPE.0), 0);
    assert!(!popup.cell.borrow().field.is_open() && !actions().contains(&Action::Close), "the second brings the name back");
    popup.send(WM_KEYDOWN, usize::from(VK_ESCAPE.0), 0);
    assert!(actions().contains(&Action::Close));
}

#[test]
fn pictures_of_a_typed_search() {
    for (name, header, dark) in [("q42_search_light", true, false), ("q42_search_dark", true, true), ("q42_search_noheader_dark", false, true)] {
        let popup = TestPopup::new(spec(header), &DEMO);
        type_text(&popup, "te");
        popup.save(name, dark);
    }
    let popup = TestPopup::new(spec(false), &DEMO);
    popup.send(WM_KEYDOWN, usize::from(VK_DOWN.0), 0);
    popup.send(WM_KEYDOWN, usize::from(VK_DOWN.0), 0);
    popup.save("q42_selection_light", false);
    let popup = TestPopup::new(spec(true), &DEMO);
    type_text(&popup, "zz");
    popup.save("q42_no_match_light", false);
}

#[test]
fn pictures_of_a_search_in_sections() {
    let mut group = Group::named("Desk");
    DEMO.iter().for_each(|(_, p)| drop(group.path.insert((*p).into(), PathData::default())));
    let (work, tools) = (group.add_section("Work"), group.add_section("Tools"));
    for (i, data) in group.path.values_mut().enumerate() {
        data.set_section(if i < 3 { Some(work) } else { Some(tools) });
    }
    let paths: Vec<&str> = DEMO.iter().map(|d| d.1).collect();
    for (name, dark) in [("q42_sections_search_light", false), ("q42_sections_search_dark", true)] {
        let popup = TestPopup::new(PopupSpec { sections: plan(&group, &paths), ..spec(true) }, &DEMO);
        type_text(&popup, "r");
        popup.save(name, dark);
    }
}
