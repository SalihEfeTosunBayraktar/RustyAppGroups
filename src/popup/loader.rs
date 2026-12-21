//! Background icon loading for open popups, with a small in-memory cache of draw-size icons.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

use super::actions::WM_POPUP_ICON;
use crate::icons::{Bgra, IconService};

/// Identifies one icon at one draw size: item path, custom icon, pixel size.
pub type IconKey = (String, Option<String>, u32);

pub struct IconResult {
    pub token: u64,
    pub key: IconKey,
    pub image: Option<Arc<Bgra>>,
}

pub struct Loader {
    tx: Sender<IconResult>,
    rx: Receiver<IconResult>,
    cache: HashMap<IconKey, Arc<Bgra>>,
    max: usize,
}

impl Loader {
    pub fn new(max: usize) -> Self {
        let (tx, rx) = mpsc::channel();
        Self { tx, rx, cache: HashMap::new(), max }
    }

    pub fn cached(&self, key: &IconKey) -> Option<Arc<Bgra>> {
        self.cache.get(key).cloned()
    }

    /// Loads `keys` on a new thread; each result wakes `controller` with `WM_POPUP_ICON`.
    pub fn load(&self, service: Arc<IconService>, controller: HWND, token: u64, keys: Vec<IconKey>) {
        if keys.is_empty() {
            return;
        }
        let (tx, wake) = (self.tx.clone(), controller.0 as isize);
        std::thread::spawn(move || {
            for key in keys {
                let custom = key.1.as_ref().map(PathBuf::from);
                let image = service.icon_scaled(&PathBuf::from(&key.0), custom.as_deref(), key.2).ok().map(Arc::new);
                if tx.send(IconResult { token, key, image }).is_err() {
                    return;
                }
                // SAFETY: Posting to our own controller window.
                unsafe {
                    let _ = PostMessageW(HWND(wake as *mut _), WM_POPUP_ICON, WPARAM(0), LPARAM(0));
                }
            }
        });
    }

    /// Results that arrived so far; successful ones enter the cache.
    pub fn drain(&mut self) -> Vec<IconResult> {
        let results: Vec<IconResult> = self.rx.try_iter().collect();
        for r in &results {
            if let Some(img) = &r.image {
                if self.cache.len() >= self.max {
                    self.cache.clear();
                }
                self.cache.insert(r.key.clone(), img.clone());
            }
        }
        results
    }
}
