//! Which popup items have an open window (Q45), and what a click then does. When it is not sure
//! that a window belongs to the item, there is none: the item starts as it always did.
//! Windows are looked up once, off the UI thread, after the popup is shown.

use std::path::Path;
use std::sync::mpsc::Sender;

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

use super::items::is_lnk;
use super::preview::{matching, target};
use crate::config::{PickerConfig, RunningConfig};
use crate::running::{self, RunningApp};
use crate::shell::com::ComGuard;
use crate::shell::lnk::{read_lnk, LnkInfo};

/// To the controller: a lookup finished.
pub const WM_POPUP_RUNNING: u32 = WM_APP + 0x44;
/// Part of the AUMID of a browser's installed web app: its windows are not the browser's.
const WEB_APP_ID: &str = "._crx_";

/// What is known about one popup item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub path: String,
    pub args: String,
    pub subgroup: bool,
}

pub struct Found {
    pub token: u64,
    /// Item path and its most recently used window.
    pub windows: Vec<(String, isize)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    Activate(isize),
    Start,
}

/// A click or Enter goes to the open window, unless a new instance was asked for.
pub fn decide(window: Option<isize>, fresh: bool) -> Click {
    match window {
        Some(hwnd) if !fresh => Click::Activate(hwnd),
        _ => Click::Start,
    }
}

/// The item's identity and whether it runs with arguments of its own.
fn identify(item: &Item, read: &impl Fn(&Path) -> Option<LnkInfo>) -> (target::Target, bool) {
    let found = target::of_path(&item.path, read);
    // A shortcut's arguments count too, except the ones that only name a packaged app
    let link_args = is_lnk(&item.path) && found.aumid.is_none() && read(Path::new(&item.path)).is_some_and(|i| !i.args.trim().is_empty());
    (found, link_args || !item.args.trim().is_empty())
}

fn same_exe(a: &target::Target, b: &target::Target) -> bool {
    matches!((&a.exe, &b.exe), (Some(x), Some(y)) if x.eq_ignore_ascii_case(y))
}

/// `windows` are in z-order, so the first match is the most recently used one.
pub fn find(
    items: &[Item],
    windows: &[(isize, RunningApp)],
    skip_exes: &[String],
    read: impl Fn(&Path) -> Option<LnkInfo>,
) -> Vec<(String, isize)> {
    let known: Vec<_> = items.iter().map(|i| identify(i, &read)).collect();
    let usable: Vec<(isize, RunningApp)> = windows.iter().filter(|(_, a)| !is_host(&a.exe, skip_exes)).cloned().collect();
    let mut out = Vec::new();
    for (item, (found, has_args)) in items.iter().zip(&known) {
        // Another item starting the same exe with arguments makes its windows ambiguous
        let shared = known.iter().any(|(other, args)| *args && same_exe(found, other));
        if item.subgroup || *has_args || shared {
            continue;
        }
        let own = usable.iter().filter(|(_, a)| found.aumid.is_some() || !a.aumid.as_deref().is_some_and(|id| id.contains(WEB_APP_ID)));
        let own: Vec<_> = own.cloned().collect();
        if let Some(window) = matching::select(found, &own, 1).first() {
            out.push((item.path.clone(), window.hwnd));
        }
    }
    out
}

/// Programs that host many different things: a window of theirs says nothing.
fn is_host(exe: &str, skip: &[String]) -> bool {
    let name = Path::new(exe).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    skip.iter().any(|s| s.eq_ignore_ascii_case(&name))
}

/// Looks up the windows of `items` and posts the answer to `controller`.
pub fn spawn(items: Vec<Item>, token: u64, picker: PickerConfig, cfg: RunningConfig, controller: isize, tx: Sender<Found>) {
    std::thread::spawn(move || {
        let _com = ComGuard::new();
        let windows = find(&items, &running::app_windows(&picker), &cfg.host_exes, |p| read_lnk(p).ok());
        crate::trace::mark("pop.running");
        if !windows.is_empty() && tx.send(Found { token, windows }).is_ok() {
            // SAFETY: Posting to our own controller window.
            unsafe {
                let _ = PostMessageW(HWND(controller as *mut _), WM_POPUP_RUNNING, WPARAM(0), LPARAM(0));
            }
        }
    });
}
