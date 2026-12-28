//! Answers "which items can open this" off the UI thread, remembering what Windows said for a while.

use std::collections::{BTreeSet, HashMap};
use std::sync::mpsc::Sender;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

use super::facts;
use super::support::{support, AppKind, Facts, Support, What};
use crate::config::DropConfig;
use crate::shell::com::ComGuard;
use crate::shell::lnk::read_lnk;

/// To the controller: a lookup finished.
pub const WM_POPUP_DROP: u32 = WM_APP + 0x45;

pub struct Answer {
    pub token: u64,
    /// Item path and what it can do with the dragged files.
    pub states: Vec<(String, Support)>,
}

#[derive(Default)]
struct Cache {
    since: Option<Instant>,
    /// By item path and arguments.
    apps: HashMap<(String, String), (AppKind, Facts)>,
    /// By extension.
    handlers: HashMap<String, BTreeSet<String>>,
}

static CACHE: Mutex<Option<Cache>> = Mutex::new(None);

fn answer(cache: &mut Cache, (path, args): &(String, String), what: &What, refused: &[String]) -> Support {
    let (kind, known) = cache.apps.entry((path.clone(), args.clone())).or_insert_with(|| {
        let kind = facts::kind(path, args, refused, |p| read_lnk(p).ok());
        let known = facts::declared(&kind);
        (kind, known)
    });
    let mut known = known.clone();
    if let Some(name) = facts::handler_name(kind) {
        for ext in &what.exts {
            let offered = cache.handlers.entry(ext.clone()).or_insert_with(|| facts::handlers(ext));
            if offered.contains(&name) {
                known.handles.insert(ext.clone());
            }
        }
    }
    support(kind, &known, what)
}

/// Looks up `items` (path, arguments) and posts the answer to `controller`.
pub fn spawn(items: Vec<(String, String)>, what: What, cfg: DropConfig, token: u64, controller: isize, tx: Sender<Answer>) {
    std::thread::spawn(move || {
        let _com = ComGuard::new();
        let mut guard = CACHE.lock().unwrap_or_else(PoisonError::into_inner);
        let cache = guard.get_or_insert_with(Cache::default);
        if cache.since.is_none_or(|t| t.elapsed() > Duration::from_secs(u64::from(cfg.cache_minutes) * 60)) {
            *cache = Cache { since: Some(Instant::now()), ..Cache::default() };
        }
        let states = items.iter().map(|item| (item.0.clone(), answer(cache, item, &what, &cfg.refused_exes))).collect();
        drop(guard);
        if tx.send(Answer { token, states }).is_ok() {
            // SAFETY: Posting to our own controller window.
            unsafe {
                let _ = PostMessageW(HWND(controller as *mut _), WM_POPUP_DROP, WPARAM(0), LPARAM(0));
            }
        }
    });
}
