//! Window actions: dismiss, item click, menu commands, edit, reorder; closing the chain.

use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::RECT;
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetWindowRect, SetWindowPos, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
};

use super::actions::{Action, MenuCommand};
use super::anim::{circ_in, slide_frames, steps};
use super::animator::{refresh_interval_ms, spawn, AnimPlan};
use super::guard::chain_lost_focus;
use super::items::PopupItem;
use super::manager::{Open, PopupManager, PopupOutcome};
use super::{grayscale, reorder};
use crate::launch;
use crate::model::GroupStore;
use crate::shell::com::ComGuard;

impl PopupManager {
    pub(super) fn on_action(&mut self, action: Action) -> Option<PopupOutcome> {
        match action {
            Action::Deactivated { token, other } => self.on_deactivated(token, other),
            Action::FocusPoll => self.on_focus_poll(),
            Action::ItemClick { token, index } => self.on_click(token, index),
            Action::Menu { token, index, command } => return self.on_menu(token, index, command),
            Action::Edit { token } => return self.edit(token),
            Action::Close => self.close_chain(),
            Action::Reordered { token, order } => self.save_order(token, order),
            Action::Hover { index, .. } => self.on_hover(index),
            Action::HoverDue { token, index } => self.on_hover_due(token, index),
            Action::Activated { token } => self.on_activated(token),
        }
        None
    }

    pub(super) fn menu_open(&self) -> bool {
        self.chain.iter().any(|o| o.cell.try_borrow().map_or(true, |w| w.menu_open))
    }

    fn on_deactivated(&mut self, token: u64, other: isize) {
        let root_only = self.chain.len() == 1 && self.chain[0].token == token;
        if root_only && !self.menu_open() && !self.in_chain(other) {
            self.close_chain();
        }
    }

    fn on_focus_poll(&mut self) {
        // SAFETY: Plain foreground query.
        let fg = unsafe { GetForegroundWindow() }.0 as isize;
        let grace = self.shared.cfg.app.animation.focus_grace_ms;
        if !self.chain.is_empty() && !self.menu_open() && chain_lost_focus(self.in_chain(fg), self.last_sub_open.elapsed(), grace) {
            self.close_chain();
        }
    }

    fn item(&self, token: u64, index: usize) -> Option<(usize, PopupItem)> {
        let pos = self.chain.iter().position(|o| o.token == token)?;
        let item = self.chain[pos].cell.try_borrow().ok()?.slots.get(index)?.item.clone();
        Some((pos, item))
    }

    fn on_click(&mut self, token: u64, index: usize) {
        let Some((pos, item)) = self.item(token, index) else { return };
        match &item.subgroup {
            Some(name) => self.open_sub(pos, name),
            None => {
                self.close_chain();
                self.launch(item, MenuCommand::Open);
            }
        }
    }

    fn on_menu(&mut self, token: u64, index: usize, command: MenuCommand) -> Option<PopupOutcome> {
        let (_, item) = self.item(token, index)?;
        match command {
            MenuCommand::EditGroup => return self.edit(token),
            MenuCommand::LaunchAll => self.launch_all(token),
            _ => self.launch(item, command),
        }
        self.close_chain();
        None
    }

    fn edit(&mut self, token: u64) -> Option<PopupOutcome> {
        let id = self.chain.iter().find(|o| o.token == token)?.group_id.clone();
        self.close_chain();
        Some(PopupOutcome::Edit(id))
    }

    fn launch(&self, item: PopupItem, command: MenuCommand) {
        let cfg = self.shared.cfg.app.launch.clone();
        std::thread::spawn(move || {
            let _com = ComGuard::new();
            let result = match command {
                MenuCommand::RunAsAdmin => launch::run_as_admin(&cfg, &item.path, &item.args),
                MenuCommand::OpenLocation => launch::open_location(&cfg, &item.path),
                _ => launch::open(&cfg, &item.path, &item.args),
            };
            if let Err(e) = result {
                eprintln!("launch {}: {e}", item.path);
            }
        });
    }

    fn launch_all(&self, token: u64) {
        let Some(open) = self.chain.iter().find(|o| o.token == token) else { return };
        let Ok(store) = GroupStore::load(&self.paths.groups_file()) else { return };
        let Some(group) = store.groups.get(&open.group_id).cloned() else { return };
        let app = self.shared.cfg.app.clone();
        std::thread::spawn(move || launch::launch_all(&app, &group));
    }

    fn save_order(&mut self, token: u64, order: Vec<String>) {
        let Some(name) = self.chain.iter().find(|o| o.token == token).map(|o| o.group_name.clone()) else { return };
        let (paths, service) = (self.paths.clone(), self.icon_service());
        let bw_suffix = self.shared.cfg.app.popup_view.bw_icon_suffix.clone();
        std::thread::spawn(move || {
            if let Err(e) = reorder::save_order(&paths, &name, &order, service.as_deref(), &bw_suffix) {
                eprintln!("save order: {e}");
            }
        });
    }

    /// Closes sub-popups at once and the root with a slide-out when it slid in.
    pub(super) fn close_chain(&mut self) {
        self.peek = false;
        self.hide_preview();
        self.chain.drain(1..).for_each(Self::destroy);
        let Some(root) = self.chain.pop() else { return };
        self.guard.closing(Instant::now());
        if let Some((group, icon)) = self.gray.take() {
            let v = &self.shared.cfg.app.popup_view;
            grayscale::restore(v.pinned_taskbar_dir.clone(), group, icon, v.pin_renotify_ms);
        }
        match root.slide {
            Some((_, origin)) => self.slide_out(root, origin),
            None => {
                Self::destroy(root);
                self.finish_close();
            }
        }
    }

    fn slide_out(&mut self, root: Open, origin: (i32, i32)) {
        let mut rc = RECT::default();
        // SAFETY: Our own window.
        unsafe {
            let _ = GetWindowRect(root.hwnd, &mut rc);
        }
        let cancel = Arc::new(AtomicBool::new(false));
        if let Ok(mut w) = root.cell.try_borrow_mut() {
            w.cancel.store(true, std::sync::atomic::Ordering::Relaxed);
            w.cancel = cancel.clone();
        }
        let anim = &self.shared.cfg.app.animation;
        let interval = refresh_interval_ms(self.shared.cfg.app.popup_view.refresh_fallback_ms);
        let frames = slide_frames((rc.left, rc.top), origin, steps(anim.window_slide_out_ms, interval), circ_in);
        spawn(AnimPlan {
            popup: root.hwnd.0 as isize, controller: self.controller.0 as isize, token: root.token, frames,
            min_duration: Duration::ZERO, slide_out: true, cancel,
        });
        self.closing.push(root);
    }

    fn finish_close(&mut self) {
        self.guard.closed();
        if let Some((group, at)) = self.pending.take() {
            self.request(&group, at);
        }
    }

    pub(super) fn anim_done(&mut self, token: u64, slide_out: bool) {
        crate::trace::mark(if slide_out { "pop.out_done" } else { "pop.in_done" });
        if slide_out {
            if let Some(i) = self.closing.iter().position(|o| o.token == token) {
                Self::destroy(self.closing.remove(i));
                self.finish_close();
            }
            return;
        }
        // The slide-in ran below the taskbar; the window becomes topmost only now (it was never topmost while visible)
        if let Some(open) = self.chain.iter().find(|o| o.token == token && o.slide.is_some()) {
            // SAFETY: Our own window; no move, size or activation change.
            unsafe {
                let _ = SetWindowPos(open.hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            }
        }
    }
}
