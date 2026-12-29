//! Window -> manager hand-off. Popup windows only queue actions and post a wake-up to the
//! controller (resident) window, so the manager never runs inside a popup's window procedure.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

/// To the controller: queued actions are waiting.
pub const WM_POPUP_ACTION: u32 = WM_APP + 0x40;
/// To the controller: icon results are waiting in the loader channel.
pub const WM_POPUP_ICON: u32 = WM_APP + 0x41;
/// To a popup: draw the next animation frame now.
pub const WM_POPUP_FRAME: u32 = WM_APP + 0x42;
/// To the controller: an animation ended (wparam = token, lparam = 1 for slide-out).
pub const WM_POPUP_ANIM_DONE: u32 = WM_APP + 0x43;

#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    Deactivated { token: u64, other: isize },
    FocusPoll,
    /// Looks for Esc and outside presses while the popup has no focus.
    DismissPoll { token: u64 },
    ItemClick { token: u64, index: usize },
    /// Middle click, Shift+click or Shift+Enter: start another instance.
    ItemNew { token: u64, index: usize },
    Menu { token: u64, index: usize, command: MenuCommand },
    Edit { token: u64 },
    Close,
    /// Files were dragged in: find out which items can open them.
    DragFiles { token: u64 },
    DropFiles { token: u64, index: usize, files: Vec<std::path::PathBuf> },
    Reordered { token: u64, order: Vec<String> },
    /// The hovered cell changed (`None`: no cell); drives hiding of the hover preview.
    Hover { token: u64, index: Option<usize> },
    /// A cell has been hovered for the preview delay.
    HoverDue { token: u64, index: usize },
    /// The window was activated (a peek becomes a normal popup).
    Activated { token: u64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuCommand {
    Open,
    RunAsAdmin,
    OpenLocation,
    EditGroup,
    LaunchAll,
    /// Another instance of a running app.
    NewInstance,
}

thread_local! {
    static QUEUE: RefCell<VecDeque<Action>> = const { RefCell::new(VecDeque::new()) };
    static CONTROLLER: Cell<isize> = const { Cell::new(0) };
}

pub fn set_controller(hwnd: HWND) {
    CONTROLLER.with(|c| c.set(hwnd.0 as isize));
}

pub fn controller() -> HWND {
    HWND(CONTROLLER.with(Cell::get) as *mut _)
}

/// Queues `action` and wakes the controller.
pub fn post(action: Action) {
    QUEUE.with(|q| q.borrow_mut().push_back(action));
    // SAFETY: Posting to our own controller window; a failed post only delays the action.
    unsafe {
        let _ = PostMessageW(controller(), WM_POPUP_ACTION, WPARAM(0), LPARAM(0));
    }
}

pub fn next() -> Option<Action> {
    QUEUE.with(|q| q.borrow_mut().pop_front())
}
