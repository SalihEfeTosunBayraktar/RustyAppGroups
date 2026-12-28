use super::search::{filtered_layout, matches, Dir, Key, Outcome, Search};
use super::spec::{HeaderPos, LabelMode, PopupSpec};
use crate::config::ConfigBundle;

fn spec(items: usize, columns: u32) -> PopupSpec {
    PopupSpec { title: "Desk".into(), items, columns, header: Some(HeaderPos::Top), card: false, labels: LabelMode::None, label_size: 12.0, sections: None }
}

fn laid(visible: &[bool]) -> super::layout::PopupLayout {
    let cfg = ConfigBundle::load_embedded().unwrap();
    filtered_layout(&spec(visible.len(), 3), &cfg.app.popup, &cfg.app.popup_view, (164.0, 214.0), visible)
}

#[test]
fn matching_ignores_case_and_every_kind_of_turkish_i() {
    for query in ["i", "I", "ı", "İ"] {
        for title in ["IntelliJ", "İzmir", "Işık", "vim"] {
            assert!(matches(title, query), "{query} in {title}");
        }
    }
    assert!(matches("Hesap Makinesi", "MAKİ"));
    assert!(matches("Kayıt Defteri", "kayit"));
    assert!(matches("i\u{307}zmir", "izmir"), "a decomposed capital İ");
    assert!(matches("ÇİZİM", "çiz"));
    assert!(!matches("Notepad", "z"));
}

#[test]
fn typing_backspace_and_escape_edit_the_query_then_close() {
    let cells = laid(&[true; 4]).cells;
    let mut s = Search::default();
    assert_eq!(s.press(Key::Char(' '), &cells), Outcome::Nothing, "a leading space is not a search");
    assert_eq!(s.press(Key::Char('n'), &cells), Outcome::Relayout);
    assert_eq!(s.press(Key::Char('\u{3}'), &cells), Outcome::Nothing, "Ctrl+C is not text");
    assert_eq!(s.press(Key::Char('o'), &cells), Outcome::Relayout);
    assert_eq!(s.press(Key::Backspace, &cells), Outcome::Relayout);
    assert_eq!(s.query, "n");
    assert_eq!(s.press(Key::Escape, &cells), Outcome::Relayout);
    assert!(s.query.is_empty() && s.selected.is_none());
    assert_eq!(s.press(Key::Backspace, &cells), Outcome::Nothing);
    assert_eq!(s.press(Key::Escape, &cells), Outcome::Close);
}

#[test]
fn arrows_and_enter_work_without_a_search() {
    // 3 columns: 0 1 2 / 3 4
    let cells = laid(&[true; 5]).cells;
    let mut s = Search::default();
    assert_eq!(s.press(Key::Enter, &cells), Outcome::Nothing, "nothing selected yet");
    let walk = |s: &mut Search, dir| {
        s.press(Key::Arrow(dir), &cells);
        s.selected.unwrap()
    };
    assert_eq!(walk(&mut s, Dir::Down), 0, "the first arrow selects the first item");
    assert_eq!(walk(&mut s, Dir::Right), 1);
    assert_eq!(walk(&mut s, Dir::Down), 4);
    assert_eq!(walk(&mut s, Dir::Down), 4, "stays at the bottom");
    assert_eq!(walk(&mut s, Dir::Right), 4, "stays at the end");
    assert_eq!(walk(&mut s, Dir::Up), 1);
    assert_eq!(walk(&mut s, Dir::Right), 2);
    assert_eq!(walk(&mut s, Dir::Right), 3, "wraps to the next row");
    assert_eq!(walk(&mut s, Dir::Down), 3);
    assert_eq!(walk(&mut s, Dir::Left), 2);
    assert_eq!(s.press(Key::Enter, &cells), Outcome::Activate(2));
}

#[test]
fn filtering_moves_the_matches_up_and_keeps_item_indexes() {
    let full = laid(&[true; 7]);
    let found = laid(&[false, false, false, false, true, false, true]);
    assert_eq!(found.cells.len(), 7, "cells stay indexed by item");
    assert_eq!(found.cells[4].button, full.cells[0].button, "first match takes the first place");
    assert_eq!(found.cells[6].button, full.cells[1].button);
    let hidden = found.cells[0].button;
    assert_eq!(hidden.width(), 0.0);
    assert_eq!(found.cell_at(hidden.left, hidden.top, 0.0), None, "a hidden item cannot be clicked");
    assert_eq!((found.width, found.height), (full.width, full.height), "the window keeps its size");
    let none = laid(&[false; 7]);
    assert!(none.cells.iter().all(|c| c.button.width() == 0.0));
    let mut s = Search { query: "zz".into(), selected: None };
    assert_eq!(s.press(Key::Enter, &none.cells), Outcome::Nothing);
    s.select_first(&none.cells);
    assert_eq!(s.selected, None);
}
