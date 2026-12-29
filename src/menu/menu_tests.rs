use super::model::{item, Entry, Key, Layout, Machine, Step};
use super::place::{place, Anchor};
use super::picture;
use crate::config::ConfigBundle;
use crate::popup::placement::IRect;

fn cfg() -> ConfigBundle {
    ConfigBundle::load_embedded().unwrap()
}

/// Open, Options, separator, Exit.
fn machine() -> Machine {
    let entries: Vec<Entry> = vec![item("Open", "open"), item("Options", "settings"), None, item("Exit", "exit")];
    let layout = Layout::new(&entries, 60.0, &cfg().app.menu_view);
    Machine::new(&entries, layout, (-50.0, -50.0))
}

fn middle(m: &Machine, row: usize) -> (f32, f32) {
    let r = m.layout.rows[row];
    (r.center_x(), r.center_y())
}

const WORK: IRect = IRect { left: 0, top: 0, right: 1000, bottom: 700 };

#[test]
fn a_menu_opens_under_its_button_and_flips_where_it_does_not_fit() {
    let button = |left, top| Anchor::Below(IRect { left, top, right: left + 30, bottom: top + 30 });
    assert_eq!(place(button(100, 100), (200, 250), WORK), (100, 130));
    assert_eq!(place(button(900, 100), (200, 250), WORK), (730, 130), "right edges aligned");
    assert_eq!(place(button(100, 600), (200, 250), WORK), (100, 350), "above the button");
    assert_eq!(place(Anchor::at(990, 690), (200, 250), WORK), (790, 440));
}

#[test]
fn a_tray_menu_stays_on_the_work_area_with_the_taskbar_on_any_side() {
    let work = IRect { left: 60, top: 40, right: 1940, bottom: 1040 };
    let size = (200, 100);
    // Taskbar below, right, above, left; then a second monitor left of the primary one
    assert_eq!(place(Anchor::Above(1800, 1060), size, work), (1600, 940));
    assert_eq!(place(Anchor::Above(1960, 900), size, work), (1740, 800));
    assert_eq!(place(Anchor::Above(1800, 20), size, work), (1600, 40));
    assert_eq!(place(Anchor::Above(30, 900), size, work), (60, 800));
    let second = IRect { left: -1920, top: 0, right: 0, bottom: 1040 };
    assert_eq!(place(Anchor::Above(-10, 1060), size, second), (-210, 940));
}

#[test]
fn a_menu_larger_than_the_work_area_starts_at_its_corner() {
    assert_eq!(place(Anchor::at(500, 500), (1200, 900), WORK), (0, 0));
}

#[test]
fn rows_stack_with_a_thin_separator_and_the_width_follows_the_text() {
    let m = cfg().app.menu_view;
    let entries: Vec<Entry> = vec![item("a", "open"), None, item("b", "exit")];
    let layout = Layout::new(&entries, 300.0, &m);
    let heights: Vec<f32> = layout.rows.iter().map(|r| r.height()).collect();
    assert_eq!(heights, [m.row_height, m.separator_height, m.row_height]);
    assert_eq!(layout.height, 2.0 * m.pad + 2.0 * m.row_height + m.separator_height);
    assert!(layout.width > 300.0 + m.icon_size);
    assert_eq!(Layout::new(&entries, 1.0, &m).width, m.min_width);
}

#[test]
fn arrows_skip_separators_and_wrap_home_and_end_jump() {
    let mut m = machine();
    let walk = |m: &mut Machine, key| {
        m.key(key);
        m.selected
    };
    assert_eq!(walk(&mut m, Key::Down), Some(0));
    assert_eq!(walk(&mut m, Key::Down), Some(1));
    assert_eq!(walk(&mut m, Key::Down), Some(3), "over the separator");
    assert_eq!(walk(&mut m, Key::Down), Some(0));
    assert_eq!(walk(&mut m, Key::Up), Some(3));
    assert_eq!(walk(&mut m, Key::Home), Some(0));
    assert_eq!(walk(&mut m, Key::End), Some(3));
    m.selected = None;
    assert_eq!(walk(&mut m, Key::Up), Some(3));
}

#[test]
fn enter_runs_the_selection_and_escape_closes() {
    let mut m = machine();
    assert_eq!(m.key(Key::Enter), Step::Nothing);
    m.select_first();
    assert_eq!(m.key(Key::Enter), Step::Pick(0));
    assert_eq!(m.key(Key::Escape), Step::Close);
}

#[test]
fn first_letters_run_a_single_match_and_cycle_through_several() {
    let mut m = machine();
    assert_eq!(m.key(Key::Char('E')), Step::Pick(3));
    assert_eq!(m.key(Key::Char('o')), Step::Redraw);
    assert_eq!(m.selected, Some(0));
    m.key(Key::Char('o'));
    assert_eq!(m.selected, Some(1));
    m.key(Key::Char('O'));
    assert_eq!(m.selected, Some(0));
    assert_eq!(m.key(Key::Char('z')), Step::Nothing);
}

#[test]
fn hover_and_keyboard_share_one_selection() {
    let mut m = machine();
    let (x, y) = middle(&m, 1);
    assert_eq!(m.pointer_move(x, y), Step::Redraw);
    assert_eq!(m.key(Key::Down), Step::Redraw);
    assert_eq!(m.selected, Some(3));
    assert_eq!(m.pointer_move(x, y), Step::Nothing, "a resting mouse does not take it back");
    assert_eq!(m.pointer_move(x + 1.0, y), Step::Redraw);
    assert_eq!(m.selected, Some(1));
    let (x, y) = middle(&m, 2);
    m.pointer_move(x, y);
    assert_eq!(m.selected, None, "a separator selects nothing");
}

#[test]
fn a_release_over_an_item_runs_it_and_a_press_outside_closes() {
    let mut m = machine();
    let (x, y) = middle(&m, 3);
    assert_eq!(m.pointer_up(x, y), Step::Pick(3));
    let (x, y) = middle(&m, 2);
    assert_eq!(m.pointer_up(x, y), Step::Nothing);
    assert_eq!(m.pointer_up(-10.0, -10.0), Step::Nothing, "the release of the opening click");
    assert_eq!(m.pointer_down(1.0, 1.0, false), Step::Nothing, "the panel's own padding");
    assert_eq!(m.pointer_down(-10.0, 5.0, false), Step::Close);
    assert_eq!(m.pointer_down(5.0, 5000.0, true), Step::RightOutside);
}

#[test]
fn every_menu_icon_parses() {
    let icons = cfg().app.menu_view.icons;
    assert_eq!(icons.len(), 16);
    for (key, d) in icons {
        assert!(!crate::ui_common::svg_path::parse(&d).is_empty(), "{key}");
    }
}

#[test]
fn the_picture_has_a_soft_edge_and_shows_the_selection() {
    let _com = crate::shell::com::ComGuard::new();
    let cfg = cfg();
    let entries = vec![item("Show", "show"), None, item("Exit", "exit")];
    let plain = picture(&cfg, &entries, None, true, 1.0).unwrap();
    let selected = picture(&cfg, &entries, Some(0), true, 1.0).unwrap();
    assert_ne!(plain, selected);
    let alpha = |x: u32, y: u32| plain.data[((y * plain.width + x) * 4 + 3) as usize];
    let shadow = cfg.app.menu_view.shadow as u32;
    assert_eq!(alpha(0, 0), 0);
    assert!((1..255).contains(&alpha(plain.width / 2, plain.height - shadow + 2)));
    assert_eq!(alpha(plain.width / 2, plain.height / 2), 255);
    let big = picture(&cfg, &entries, None, false, 1.5).unwrap();
    assert!(big.width.abs_diff(plain.width * 3 / 2) <= 2);
}
