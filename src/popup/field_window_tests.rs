//! The field on a hidden popup window: opening by key and click, timers, growth and pictures
//! (tests/out/q42_morph_*.png, q42_band_*.png).

use std::time::{Duration, Instant};

use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_ESCAPE, VK_RIGHT};
use windows::Win32::UI::WindowsAndMessaging::{
    GetWindowRect, KillTimer, SetWindowPos, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER, WM_CHAR, WM_KEYDOWN, WM_LBUTTONDOWN,
    WM_LBUTTONUP, WM_TIMER,
};

use super::search_window::{grows_up, CARET_TIMER, IDLE_TIMER, MORPH_TIMER};
use super::spec::{HeaderPos, LabelMode, PopupSpec};
use super::test_window::{TestPopup, DEMO};

fn spec(header: Option<HeaderPos>) -> PopupSpec {
    PopupSpec { title: "Development".into(), items: 0, columns: 3, header, card: header.is_some(), labels: LabelMode::Bottom, label_size: 12.0, sections: None }
}

fn click_name(popup: &TestPopup) {
    let at = popup.cell.borrow().layout.header.as_ref().map(|h| (h.text.left as isize + 4, h.text.center_y() as isize));
    let (x, y) = at.expect("a header");
    popup.send(WM_LBUTTONDOWN, 0, x | (y << 16));
    popup.send(WM_LBUTTONUP, 0, x | (y << 16));
}

fn rect(hwnd: HWND) -> RECT {
    let mut rc = RECT::default();
    // SAFETY: A live window of this thread.
    unsafe { GetWindowRect(hwnd, &mut rc).unwrap() };
    rc
}

fn running(hwnd: HWND, id: usize) -> bool {
    // SAFETY: Fails when there is no such timer.
    unsafe { KillTimer(hwnd, id) }.is_ok()
}

#[test]
fn the_name_opens_the_field_and_no_timer_outlives_it() {
    let popup = TestPopup::new(spec(Some(HeaderPos::Top)), &DEMO);
    popup.send(WM_KEYDOWN, usize::from(VK_RIGHT.0), 0);
    assert!(!popup.cell.borrow().field.is_open(), "arrows do not open it");
    click_name(&popup);
    assert!(popup.cell.borrow().field.is_open());
    assert!(running(popup.hwnd, IDLE_TIMER) && running(popup.hwnd, MORPH_TIMER));
    popup.send(WM_TIMER, IDLE_TIMER, 0);
    assert!(popup.cell.borrow().field.is_open(), "not due yet");
    popup.send(WM_CHAR, usize::from(b'n'), 0);
    assert!(!running(popup.hwnd, IDLE_TIMER), "text keeps the field");
    popup.cell.borrow_mut().animate_field = false;
    popup.send(WM_KEYDOWN, usize::from(VK_ESCAPE.0), 0);
    popup.send(WM_KEYDOWN, usize::from(VK_ESCAPE.0), 0);
    assert!([MORPH_TIMER, IDLE_TIMER, CARET_TIMER].iter().all(|id| !running(popup.hwnd, *id)));
}

#[test]
fn letters_typed_during_the_morph_are_all_kept() {
    let popup = TestPopup::new(spec(Some(HeaderPos::Top)), &DEMO);
    "char".bytes().for_each(|c| popup.send(WM_CHAR, usize::from(c), 0));
    assert_eq!(popup.cell.borrow().search.query, "char");
}

#[test]
fn a_popup_without_a_name_row_grows_and_shrinks_back() {
    assert!(grows_up(500, 36, 0, false));
    assert!(!grows_up(20, 36, 0, false), "no room above");
    assert!(!grows_up(500, 36, 0, true), "taskbar on top: grow away from it");
    for (top, up) in [(500, true), (0, false)] {
        let popup = TestPopup::new(spec(None), &DEMO);
        popup.cell.borrow_mut().animate_field = false;
        // SAFETY: Positions our own hidden window.
        unsafe { SetWindowPos(popup.hwnd, None, 0, top, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE).unwrap() };
        let before = rect(popup.hwnd);
        popup.send(WM_CHAR, usize::from(b'n'), 0);
        let grown = rect(popup.hwnd);
        let view = popup.cell.borrow().field_view(Instant::now());
        assert_eq!(view.shift, view.extra, "items move by the growth inside the window");
        let extra = view.extra as i32;
        let expected = if up { (before.top - extra, before.bottom) } else { (before.top, before.bottom + extra) };
        assert_eq!((grown.top, grown.bottom), expected);
        popup.send(WM_KEYDOWN, usize::from(VK_ESCAPE.0), 0);
        popup.send(WM_KEYDOWN, usize::from(VK_ESCAPE.0), 0);
        assert_eq!(rect(popup.hwnd), before);
    }
}

#[test]
fn pictures_of_the_morph() {
    for (kind, header) in [("morph", Some(HeaderPos::Top)), ("band", None)] {
        for dark in [false, true] {
            let popup = TestPopup::new(spec(header), &DEMO);
            let start = Instant::now();
            match header {
                Some(_) => click_name(&popup),
                // Without a name row typing opens it
                None => popup.send(WM_CHAR, usize::from(b't'), 0),
            }
            let theme = if dark { "dark" } else { "light" };
            for (step, ms) in [("start", 0), ("middle", 25), ("end", 1000)] {
                popup.save_at(&format!("q42_{kind}_{step}_{theme}"), dark, start + Duration::from_millis(ms));
            }
        }
    }
}

#[test]
fn a_click_shift_click_and_middle_click_say_which_instance() {
    use super::actions::{next, Action};
    use windows::Win32::UI::WindowsAndMessaging::{WM_MBUTTONDOWN, WM_MBUTTONUP};

    let popup = TestPopup::new(spec(Some(HeaderPos::Top)), &DEMO);
    let button = popup.cell.borrow().layout.cells[1].button;
    let at = button.center_x() as isize | ((button.center_y() as isize) << 16);
    std::iter::from_fn(next).for_each(drop);
    for (down, up, keys) in [(WM_LBUTTONDOWN, WM_LBUTTONUP, 0), (WM_LBUTTONDOWN, WM_LBUTTONUP, 4), (WM_MBUTTONDOWN, WM_MBUTTONUP, 0)] {
        popup.send(down, keys, at);
        popup.send(up, keys, at);
    }
    let asked: Vec<Action> = std::iter::from_fn(next).filter(|a| !matches!(a, Action::Hover { .. })).collect();
    let (click, fresh) = (Action::ItemClick { token: 1, index: 1 }, Action::ItemNew { token: 1, index: 1 });
    assert_eq!(asked, [click, fresh.clone(), fresh]);
}

#[test]
fn pictures_of_running_apps() {
    for dark in [false, true] {
        let popup = TestPopup::new(spec(Some(HeaderPos::Top)), &DEMO);
        popup.cell.borrow_mut().set_windows(&[(DEMO[0].1.into(), 1), (DEMO[2].1.into(), 2), (DEMO[4].1.into(), 3)]);
        popup.save(if dark { "q45_running_dark" } else { "q45_running_light" }, dark);
    }
}

#[test]
fn dragged_files_light_up_who_can_and_only_they_take_the_drop() {
    use super::actions::{next, Action};
    use super::drop::support::Support;
    use windows::Win32::Foundation::POINT;
    use windows::Win32::Graphics::Gdi::ClientToScreen;

    let popup = TestPopup::new(spec(Some(HeaderPos::Top)), &DEMO);
    std::iter::from_fn(next).for_each(drop);
    let states = |i: usize| match i {
        0 | 2 => Support::Can,
        3 => Support::Unknown,
        _ => Support::Cannot,
    };
    let screen = |i: usize| {
        let c = popup.cell.borrow().layout.cells[i].button;
        let mut pt = POINT { x: c.center_x() as i32, y: c.center_y() as i32 };
        // SAFETY: Our own hidden window.
        unsafe { ClientToScreen(popup.hwnd, &mut pt).unwrap() };
        (pt.x, pt.y)
    };
    let files = vec![std::path::PathBuf::from("photo.png")];
    let (can, cannot, unknown) = (screen(0), screen(1), screen(3));
    {
        let mut w = popup.cell.borrow_mut();
        w.drag_enter(files.clone());
        w.set_drop_states(DEMO.iter().enumerate().map(|(i, d)| (d.1.to_string(), states(i))).collect());
        assert!(!w.drag_over(cannot), "the drop is refused");
        assert!(w.drag_over(unknown) && w.drag_over(can));
    }
    for (name, dark) in [("q46_drop_light", false), ("q46_drop_dark", true)] {
        popup.save(name, dark);
    }
    assert!(popup.cell.borrow_mut().drag_drop(can));
    let asked: Vec<Action> = std::iter::from_fn(next).collect();
    assert_eq!(asked, [Action::DragFiles { token: 1 }, Action::DropFiles { token: 1, index: 0, files }]);
    assert!(popup.cell.borrow().dropping.is_none());
}

#[test]
fn a_drag_that_left_and_ended_closes_the_popup() {
    use super::actions::{next, Action};

    let popup = TestPopup::new(spec(Some(HeaderPos::Top)), &DEMO);
    std::iter::from_fn(next).for_each(drop);
    let mut w = popup.cell.borrow_mut();
    w.drag_enter(vec!["a.txt".into()]);
    w.drag_leave();
    assert!(w.dropping.is_some(), "still dragging: stays open");
    w.drag_enter(vec!["a.txt".into()]);
    assert!(w.dropping.as_ref().is_some_and(|d| !d.left), "came back");
    w.drag_leave();
    w.end_left_drag();
    assert!(w.dropping.is_none());
    assert_eq!(std::iter::from_fn(next).collect::<Vec<_>>(), [Action::DragFiles { token: 1 }, Action::Close]);
}

#[test]
fn a_press_elsewhere_holds_the_popup_until_it_ends() {
    use super::actions::{next, Action};

    let popup = TestPopup::new(spec(Some(HeaderPos::Top)), &DEMO);
    std::iter::from_fn(next).for_each(drop);
    let mut w = popup.cell.borrow_mut();
    assert!(super::drop::target::register(popup.hwnd, std::rc::Rc::downgrade(&popup.cell)), "OLE takes the window");
    super::drop::target::revoke(popup.hwnd);
    w.hold_for_drag();
    w.drag_enter(Vec::new());
    assert!(w.dropping.as_ref().is_some_and(|d| d.left), "not files: still just held");
    assert!(!w.drag_drop((0, 0)));
    w.hold_for_drag();
    w.end_left_drag();
    assert_eq!(std::iter::from_fn(next).last(), Some(Action::Close));
}
