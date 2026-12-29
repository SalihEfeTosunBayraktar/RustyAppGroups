//! The menu window: its UI Automation names (never shown), and the modal loop (run on a hidden
//! desktop only: `cargo test menu_loop -- --ignored`).

use std::sync::mpsc;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
use windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation, IUIAutomationElement, IUIAutomationInvokePattern, TreeScope_Children, UIA_InvokePatternId,
    UIA_MenuControlTypeId, UIA_MenuItemControlTypeId,
};
use windows::Win32::UI::WindowsAndMessaging::*;

use super::{item, prepare, show, window, Anchor, Entry, Outcome};
use crate::config::ConfigBundle;
use crate::shell::com::ComGuard;

fn entries() -> Vec<Entry> {
    vec![item("Göster", "show"), item("Ayarlar", "settings"), None, item("Çıkış", "exit")]
}

/// An invisible window of the test thread that owns the menu.
fn owner(visible: bool) -> HWND {
    let style = if visible { WS_POPUP | WS_VISIBLE } else { WS_POPUP };
    // SAFETY: A system class window.
    unsafe { CreateWindowExW(Default::default(), windows::core::w!("STATIC"), None, style, 0, 0, 50, 50, None, None, None, None) }.unwrap()
}

fn pump() {
    let mut msg = MSG::default();
    // SAFETY: Plain message pumping on this thread.
    unsafe {
        while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
            DispatchMessageW(&msg);
        }
    }
}

fn describe(client: &IUIAutomation, element: &IUIAutomationElement) -> windows::core::Result<(String, Vec<(String, bool)>)> {
    // SAFETY: UI Automation client calls on live elements.
    unsafe {
        assert_eq!(element.CurrentControlType()?, UIA_MenuControlTypeId);
        let children = element.FindAll(TreeScope_Children, &client.CreateTrueCondition()?)?;
        let mut items = Vec::new();
        for i in 0..children.Length()? {
            let child = children.GetElement(i)?;
            let is_item = child.CurrentControlType()? == UIA_MenuItemControlTypeId;
            items.push((child.CurrentName()?.to_string(), is_item));
        }
        let last = children.GetElement(children.Length()? - 1)?;
        last.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId)?.Invoke()?;
        Ok((element.CurrentName()?.to_string(), items))
    }
}

#[test]
fn a_screen_reader_sees_a_menu_with_named_items_and_can_invoke_one() {
    let _com = ComGuard::new();
    let cfg = ConfigBundle::load_embedded().unwrap();
    let menu = prepare(&cfg, &entries(), Anchor::at(100, 100), true, (0, 0)).unwrap();
    let owner = owner(false);
    let hwnd = window::create(owner, "AppGroupRsMenuTest", &menu).unwrap();
    menu.tree.hwnd.set(hwnd.0 as isize);
    let (send, receive) = mpsc::channel();
    let target = hwnd.0 as isize;
    let client = std::thread::spawn(move || {
        // SAFETY: COM and UI Automation client of this thread.
        let found = unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let client: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).unwrap();
            client.ElementFromHandle(HWND(target as *mut _)).and_then(|e| describe(&client, &e))
        };
        send.send(found.map_err(|e| e.to_string())).unwrap();
    });
    let until = Instant::now() + Duration::from_secs(30);
    let found = loop {
        pump();
        if let Ok(found) = receive.try_recv() {
            break found;
        }
        assert!(Instant::now() < until, "UI Automation did not answer");
        std::thread::sleep(Duration::from_millis(2));
    };
    pump();
    client.join().unwrap();
    let (name, items) = found.unwrap();
    assert_eq!(name, cfg.app.app.app_name);
    let names: Vec<String> = items.iter().filter(|(_, is_item)| *is_item).map(|(n, _)| n.clone()).collect();
    assert_eq!(names, ["Göster", "Ayarlar", "Çıkış"]);
    assert_eq!(menu.done.get(), Some(Outcome::Picked(3)));
    window::destroy(hwnd);
    // SAFETY: Our own window.
    unsafe {
        let _ = DestroyWindow(owner);
    }
}

/// Opens the menu and plays `messages` into it from inside its own loop (posted, never real input).
fn play(owner: HWND, messages: &[(u32, usize, isize)]) -> Outcome {
    let cfg = ConfigBundle::load_embedded().unwrap();
    for &(msg, w, l) in messages {
        // Keyboard goes to the owner as in real use; the rest to the menu once it exists
        if matches!(msg, WM_KEYDOWN | WM_SYSKEYDOWN) {
            // SAFETY: Posting to our own window.
            unsafe { PostMessageW(owner, msg, WPARAM(w), LPARAM(l)).unwrap() };
        }
    }
    let rest: Vec<(u32, usize, isize)> = messages.iter().copied().filter(|m| !matches!(m.0, WM_KEYDOWN | WM_SYSKEYDOWN)).collect();
    let class: Vec<u16> = cfg.app.menu_view.window_class.encode_utf16().chain([0]).collect();
    let sender = std::thread::spawn(move || {
        if rest.is_empty() {
            return;
        }
        let until = Instant::now() + Duration::from_secs(5);
        while Instant::now() < until {
            // SAFETY: Looks up and posts to the menu window of this process.
            unsafe {
                if let Ok(menu) = FindWindowW(windows::core::PCWSTR(class.as_ptr()), None) {
                    std::thread::sleep(Duration::from_millis(100));
                    for &(msg, w, l) in &rest {
                        let _ = PostMessageW(menu, msg, WPARAM(w), LPARAM(l));
                    }
                    return;
                }
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    });
    let outcome = show(owner, &cfg, &entries(), Anchor::at(100, 100), true);
    sender.join().unwrap();
    pump();
    outcome
}

fn point(x: i32, y: i32) -> isize {
    ((y << 16) | (x & 0xFFFF)) as isize
}

#[test]
#[ignore = "shows menu windows: run on a hidden desktop only"]
fn menu_loop_answers_keyboard_and_mouse() {
    let _com = ComGuard::new();
    let owner = owner(true);
    // SAFETY: Our own window.
    unsafe {
        let _ = SetForegroundWindow(owner);
    }
    let key = |vk: u16| (WM_KEYDOWN, usize::from(vk), 0);
    let (down, end, enter, escape) = (key(0x28), key(0x23), key(0x0D), key(0x1B));
    assert_eq!(play(owner, &[down, down, enter]), Outcome::Picked(1));
    assert_eq!(play(owner, &[end, enter]), Outcome::Picked(3));
    assert_eq!(play(owner, &[escape]), Outcome::Dismissed);
    assert_eq!(play(owner, &[(WM_SYSKEYDOWN, 0x79, 0)]), Outcome::Dismissed, "F10");
    // A letter key: the loop turns it into the character
    assert_eq!(play(owner, &[key(u16::from(b'A'))]), Outcome::Picked(1));
    // Release over the first row (panel origin = window origin + shadow)
    assert_eq!(play(owner, &[(WM_LBUTTONUP, 0, point(60, 16 + 4 + 18))]), Outcome::Picked(0));
    assert!(matches!(play(owner, &[(WM_LBUTTONDOWN, 1, point(-40, -40))]), Outcome::Dismissed));
    assert!(matches!(play(owner, &[(WM_RBUTTONDOWN, 2, point(-40, -40))]), Outcome::RightOutside(..)));
    assert_eq!(play(owner, &[(WM_CAPTURECHANGED, 0, 0)]), Outcome::Dismissed);
    // No window left behind
    let class = windows::core::w!("AppGroupRsMenu");
    // SAFETY: A window lookup.
    assert!(unsafe { FindWindowW(class, None) }.is_err());
}

#[test]
#[ignore = "shows menu windows: run on a hidden desktop only"]
fn menu_loop_over_a_popup_leaves_the_popup_open() {
    use crate::popup::actions::{self, Action, MenuCommand};
    use crate::popup::test_window::{TestPopup, DEMO};
    use crate::popup::spec::{LabelMode, PopupSpec};
    let spec = PopupSpec { title: "Test".into(), items: 3, columns: 3, header: None, card: false, labels: LabelMode::None, label_size: 12.0, sections: None };
    let popup = TestPopup::new(spec, &DEMO[..3]);
    let cell = popup.cell.borrow().layout.cells[0].button;
    // SAFETY: Our own window.
    unsafe {
        let _ = ShowWindow(popup.hwnd, SW_SHOW);
        let _ = SetForegroundWindow(popup.hwnd);
    }
    while actions::next().is_some() {}
    let owner = popup.hwnd.0 as isize;
    let keys = std::thread::spawn(move || {
        let class = windows::core::w!("AppGroupRsMenu");
        // SAFETY: A lookup and posts to windows of this process.
        unsafe {
            for _ in 0..500 {
                if FindWindowW(class, None).is_ok() {
                    std::thread::sleep(Duration::from_millis(100));
                    for vk in [0x28usize, 0x0D] {
                        let _ = PostMessageW(HWND(owner as *mut _), WM_KEYDOWN, WPARAM(vk), LPARAM(0));
                    }
                    return;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
        }
    });
    popup.send(WM_RBUTTONUP, 0, point(cell.center_x() as i32, cell.center_y() as i32));
    keys.join().unwrap();
    let posted: Vec<Action> = std::iter::from_fn(actions::next).collect();
    assert!(posted.iter().any(|a| matches!(a, Action::Menu { index: 0, command: MenuCommand::Open, .. })), "{posted:?}");
    assert!(!posted.iter().any(|a| matches!(a, Action::Deactivated { .. } | Action::Close)), "{posted:?}");
    assert!(!popup.cell.borrow().menu_open);
    // SAFETY: A handle check.
    assert!(unsafe { IsWindow(popup.hwnd) }.as_bool());
}
