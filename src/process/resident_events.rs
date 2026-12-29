//! State and message handling of the resident instance.

use std::path::PathBuf;

use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::UI::WindowsAndMessaging::{
    DestroyWindow, GetCursorPos, PostQuitMessage, RegisterWindowMessageW, WM_COPYDATA, WM_DESTROY, WM_TIMER,
};

use super::hotkeys::{Hotkeys, WindowHotkeys};
use super::language;
use super::message::{ClickPoint, Message};
use super::router::Router;
use crate::app_windows::{EditorWin, MainWin, SharedHost, WindowsHost};
use crate::config::{ConfigBundle, Locale};
use crate::forms::requests::{self, WM_FORMS_REQUEST};
use crate::launch::launch_all;
use crate::model::{GroupStore, Settings};
use crate::paths::DataPaths;
use crate::peek::{PeekTracker, PEEK_TIMER};
use crate::popup::{LazyPopupHost, PopupOutcome};
use crate::shell::com::ComGuard;
use crate::shell::pin_cleanup::{cleanup_leftovers, PinGroup};
use crate::shell::pinned::pinned_dir;
use crate::tray::{self, TrayAction, TrayEvent, TrayManager, WM_TRAY};

const TASKBAR_CREATED: windows::core::PCWSTR = w!("TaskbarCreated");

pub struct ResidentApp {
    pub cfg: ConfigBundle,
    pub paths: DataPaths,
    pub settings: Settings,
    pub store: GroupStore,
    pub router: Router<LazyPopupHost, MainWin, EditorWin>,
    pub windows: SharedHost,
    pub peek: PeekTracker,
    pub(super) hwnd: HWND,
    pub(super) hotkeys: Hotkeys,
    pub(super) hotkeys_paused: bool,
    /// The data folder watcher runs (started with the first shortcut key).
    pub(super) watching: bool,
    pub(super) store_stamp: Option<std::time::SystemTime>,
    tray: Option<TrayManager>,
    taskbar_created: u32,
}

impl ResidentApp {
    pub fn new(cfg: ConfigBundle, paths: DataPaths, settings: Settings, store: GroupStore) -> Self {
        let windows: SharedHost = std::rc::Rc::new(std::cell::RefCell::new(WindowsHost::new(cfg.clone(), paths.clone())));
        let router = Router::new(LazyPopupHost::new(cfg.clone(), paths.clone()), MainWin(windows.clone()), EditorWin(windows.clone()));
        let peek = PeekTracker::new(&cfg.app.popup_view);
        Self {
            cfg, paths, settings, store, router, windows, peek, hwnd: HWND::default(), hotkeys: Hotkeys::default(),
            hotkeys_paused: false, watching: false, store_stamp: None, tray: None, taskbar_created: 0,
        }
    }

    fn locale(&self) -> &Locale {
        let code = language::resolve(&self.settings.language, &language::system_locale_name());
        self.cfg.locales.pick(code)
    }

    /// Called once the window exists: create the tray and register for `TaskbarCreated`.
    pub fn attach(&mut self, hwnd: HWND) {
        // SAFETY: registers a system-wide message name.
        self.taskbar_created = unsafe { RegisterWindowMessageW(TASKBAR_CREATED) };
        self.router.popup.set_controller(hwnd);
        requests::set_controller(hwnd);
        self.tray = Some(TrayManager::new(hwnd, self.cfg.app.tray.clone()));
        self.sync_tray();
        self.peek.attach(hwnd);
        self.peek.set_groups(&self.store);
        self.peek.set_enabled(self.settings.enable_taskbar_peek);
        self.attach_hotkeys(hwnd);
        self.watch_updates();
        // Isolated test instances (IPC suffix set) never touch the user's taskbar pins
        if std::env::var_os(&self.cfg.app.ipc.isolate_env).is_none() {
            self.clean_legacy_pins();
        }
    }

    /// Q31 one-time cleanup of grayscale leftovers (pins and `_bw`/`_alt` files); off the UI thread.
    fn clean_legacy_pins(&self) {
        let v = &self.cfg.app.popup_view;
        let groups: Vec<PinGroup> = self.store.groups.values().map(|g| PinGroup { name: g.group_name.clone(), icon: PathBuf::from(&g.group_icon) }).collect();
        let (dir, root, suffixes) = (pinned_dir(&v.pinned_taskbar_dir), self.paths.groups_dir(), v.legacy_icon_suffixes.clone());
        let Some(exe) = std::env::current_exe().ok().and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned())) else { return };
        let Some(dir) = dir else { return };
        std::thread::spawn(move || {
            let _com = ComGuard::new();
            cleanup_leftovers(&dir, &exe, &groups, &root, &suffixes);
        });
    }

    /// Re-reads nothing: syncs tray icons with the current store and settings.
    pub fn sync_tray(&mut self) {
        let desired = tray::desired_entries(
            &self.store,
            self.settings.show_system_tray_icon,
            &self.cfg.app.app.app_name,
            &self.cfg.app.tray,
        );
        if let Some(manager) = self.tray.as_mut() {
            manager.sync(&desired);
        }
    }

    pub fn handle(&mut self, hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> Option<LRESULT> {
        if msg == WM_COPYDATA {
            return Some(self.on_copy_data(lparam));
        }
        if let Some(outcome) = self.router.popup.handle_message(msg, wparam, lparam) {
            if let Some(PopupOutcome::Edit(id)) = outcome {
                self.router.dispatch(&Message::ShowEdit { id });
            }
            return Some(LRESULT(0));
        }
        if msg == WM_TIMER && wparam.0 == PEEK_TIMER {
            self.peek.tick(&mut self.router.popup);
            return Some(LRESULT(0));
        }
        if self.handle_hotkey_message(msg, wparam) || self.handle_update_message(msg, wparam.0) {
            return Some(LRESULT(0));
        }
        if msg == WM_FORMS_REQUEST {
            self.on_requests();
            return Some(LRESULT(0));
        }
        if msg == WM_TRAY {
            self.on_tray(hwnd, wparam.0 as u32, lparam.0);
            return Some(LRESULT(0));
        }
        if self.taskbar_created != 0 && msg == self.taskbar_created {
            if let Some(manager) = self.tray.as_mut() {
                manager.re_add_all();
            }
            return Some(LRESULT(0));
        }
        if msg == WM_DESTROY {
            self.tray = None;
            self.hotkeys.release(&mut WindowHotkeys(hwnd));
            // SAFETY: ends this thread's message loop.
            unsafe { PostQuitMessage(0) };
            return Some(LRESULT(0));
        }
        None
    }

    fn on_copy_data(&mut self, lparam: LPARAM) -> LRESULT {
        // SAFETY: WM_COPYDATA guarantees lparam points to a COPYDATASTRUCT for the call's duration.
        let cds = unsafe { &*(lparam.0 as *const COPYDATASTRUCT) };
        if cds.dwData != self.cfg.app.ipc.copydata_id || cds.lpData.is_null() {
            return LRESULT(0);
        }
        crate::trace::mark("res.copydata");
        let units = cds.cbData as usize / std::mem::size_of::<u16>();
        // SAFETY: the sender supplied `cbData` bytes of UTF-16 at `lpData`.
        let wide = unsafe { std::slice::from_raw_parts(cds.lpData as *const u16, units) };
        let text = String::from_utf16_lossy(wide);
        match Message::decode(&text, &self.cfg.app.ipc) {
            Some(message) => {
                self.router.dispatch(&message);
                LRESULT(1)
            }
            None => LRESULT(0),
        }
    }

    fn on_tray(&mut self, hwnd: HWND, uid: u32, lparam: isize) {
        let Some(event) = TrayEvent::from_lparam(lparam) else { return };
        let is_main = self.tray.as_ref().is_some_and(|t| t.is_main(uid));
        let group_id = tray::group_id_for_uid(uid, &self.cfg.app.tray).filter(|_| !is_main);
        match (event, is_main, group_id) {
            (TrayEvent::Click | TrayEvent::DoubleClick, true, _) => self.router.dispatch(&Message::ShowMain),
            (TrayEvent::Menu, true, _) => self.run_menu(hwnd, uid, None),
            (TrayEvent::Click, false, Some(id)) => self.open_group_popup(&id),
            (TrayEvent::Menu, false, Some(id)) => self.run_menu(hwnd, uid, Some(id)),
            _ => {}
        }
    }

    fn open_group_popup(&mut self, id: &str) {
        let Some(group) = self.store.groups.get(id) else { return };
        let mut pt = POINT::default();
        // SAFETY: plain cursor query.
        unsafe {
            let _ = GetCursorPos(&mut pt);
        }
        let message = Message::Popup { group: group.group_name.clone(), at: ClickPoint { x: pt.x, y: pt.y } };
        self.router.dispatch(&message);
    }

    fn run_menu(&mut self, hwnd: HWND, uid: u32, group_id: Option<String>) {
        let items = match group_id {
            Some(_) => tray::group_items(self.locale()),
            None => tray::main_items(self.locale()),
        };
        let dark = self.windows.try_borrow().map_or(true, |w| w.dark());
        let Some(command) = tray::track(hwnd, uid, &items, &self.cfg, dark) else { return };
        match tray::action_for(command, group_id.as_deref()) {
            Some(TrayAction::ShowMain) => self.router.dispatch(&Message::ShowMain),
            Some(TrayAction::EditGroup(id)) => self.router.dispatch(&Message::ShowEdit { id }),
            Some(TrayAction::LaunchAll(id)) => self.launch_group(&id),
            // SAFETY: destroying our own window triggers WM_DESTROY and the loop exit.
            Some(TrayAction::Exit) => unsafe {
                let _ = DestroyWindow(hwnd);
            },
            None => {}
        }
    }

    fn launch_group(&self, id: &str) {
        let Some(group) = self.store.groups.get(id).cloned() else { return };
        let config = self.cfg.app.clone();
        std::thread::spawn(move || {
            launch_all(&config, &group);
        });
    }
}
