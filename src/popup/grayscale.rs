//! Grayscale pinned-icon swap while the popup is open (`UseGrayscaleIcon`).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread::JoinHandle;
use std::time::Duration;

use crate::icons::IconService;
use crate::shell::com::ComGuard;
use crate::shell::pinned::{find_pinned, pinned_dir, point_icon, refresh_item, repair_pins};

#[derive(Default)]
pub(super) struct GenTracker {
    next: u64,
    latest: HashMap<String, u64>,
}

impl GenTracker {
    // Grup adına göre sıra numarası vererek eski iş parçacıklarının yeni durumu ezmesini engeller
    // Issues a per-group sequence token so stale threads cannot overwrite newer state
    pub(super) fn claim(&mut self, group: &str) -> u64 {
        self.next += 1;
        let token = self.next;
        self.latest.insert(group.to_lowercase(), token);
        token
    }

    pub(super) fn is_current(&self, group: &str, token: u64) -> bool {
        self.latest.get(&group.to_lowercase()).copied() == Some(token)
    }
}

fn tracker() -> &'static Mutex<GenTracker> {
    static TRACKER: OnceLock<Mutex<GenTracker>> = OnceLock::new();
    TRACKER.get_or_init(|| Mutex::new(GenTracker::default()))
}

fn apply_lock() -> &'static Mutex<()> {
    static APPLY: OnceLock<Mutex<()>> = OnceLock::new();
    APPLY.get_or_init(|| Mutex::new(()))
}

fn claim_gen(group: &str) -> u64 {
    tracker().lock().unwrap_or_else(|e| e.into_inner()).claim(group)
}

fn is_current_gen(group: &str, token: u64) -> bool {
    tracker().lock().unwrap_or_else(|e| e.into_inner()).is_current(group, token)
}

fn apply_if_current(group: &str, token: u64, apply: impl FnOnce()) {
    let _guard = apply_lock().lock().unwrap_or_else(|e| e.into_inner());
    if is_current_gen(group, token) {
        apply();
    }
}

/// `<dir>\<stem><suffix>` next to the group icon.
pub fn bw_path(icon: &Path, suffix: &str) -> Option<PathBuf> {
    let stem = icon.file_stem()?.to_string_lossy().into_owned();
    Some(icon.with_file_name(format!("{stem}{suffix}")))
}

/// Whether `bw` must be regenerated from `icon` (missing, older, or missing timestamp).
pub fn needs_regen(icon: &Path, bw: &Path) -> bool {
    if !bw.is_file() {
        return true;
    }
    let icon_mtime = std::fs::metadata(icon).and_then(|m| m.modified()).ok();
    let bw_mtime = std::fs::metadata(bw).and_then(|m| m.modified()).ok();
    match (icon_mtime, bw_mtime) {
        (Some(src), Some(dst)) => src > dst,
        (Some(_), None) => true,
        _ => false,
    }
}

/// Removes a stale sibling grayscale icon next to `icon`, ignoring absence.
pub fn remove_stale_bw(icon: &Path, suffix: &str) {
    let Some(bw) = bw_path(icon, suffix) else { return };
    if let Err(e) = std::fs::remove_file(&bw) {
        if e.kind() != std::io::ErrorKind::NotFound {
            eprintln!("remove stale bw icon {}: {e}", bw.display());
        }
    }
}

/// Points the group's pinned shortcut in `dir` at `icon`; returns the shortcut when one was found.
fn point_pinned(dir: Option<&Path>, group: &str, icon: &Path, notify: &dyn Fn(&Path)) -> Option<PathBuf> {
    let _com = ComGuard::new();
    let lnk = dir.and_then(|d| find_pinned(d, group))?;
    // Per-item notification only, and none when the shortcut already shows `icon`: a global
    // SHCNE_ASSOCCHANGED here made Explorer repaint the desktop icons on every open/close.
    if let Err(e) = point_icon(&lnk, icon, &mut |p| notify(p)) {
        eprintln!("point pinned icon {}: {e}", lnk.display());
    }
    Some(lnk)
}

/// Points the pinned shortcut at the grayscale variant, regenerating it when missing or stale.
pub fn swap_in(service: Arc<IconService>, dir: String, suffix: String, group: String, icon: PathBuf) {
    let token = claim_gen(&group);
    std::thread::spawn(move || {
        if !is_current_gen(&group, token) {
            return;
        }
        let Some(bw) = bw_path(&icon, &suffix) else { return };
        if needs_regen(&icon, &bw) {
            let Ok(img) = service.load_bitmap(&icon) else { return };
            if !is_current_gen(&group, token) || service.write_bw_ico(&img, &bw).is_err() {
                return;
            }
        }
        apply_if_current(&group, token, || {
            point_pinned(pinned_dir(&dir).as_deref(), &group, &bw, &refresh_item);
        });
    });
}

/// Points the pinned shortcut back at the regular group icon; see `restore_at`.
pub fn restore(dir: String, group: String, icon: PathBuf, renotify_ms: u32) {
    restore_at(pinned_dir(&dir), group, icon, renotify_ms, refresh_item);
}

/// Restores the colour icon of `group`'s pin in `dir`, then reports the shortcut to `notify` once
/// more after `renotify_ms` (0 = never) unless the group was opened again meanwhile (Q31: the
/// taskbar kept the grayscale icon when the restore update arrived while it still loaded the
/// swap-in one; the lone UPDATEITEM was lost, and the .lnk already showed the colour icon).
pub(super) fn restore_at(dir: Option<PathBuf>, group: String, icon: PathBuf, renotify_ms: u32, notify: impl Fn(&Path) + Send + 'static) -> JoinHandle<()> {
    let token = claim_gen(&group);
    std::thread::spawn(move || {
        let mut lnk = None;
        apply_if_current(&group, token, || lnk = point_pinned(dir.as_deref(), &group, &icon, &notify));
        let Some(lnk) = lnk.filter(|_| renotify_ms > 0) else { return };
        std::thread::sleep(Duration::from_millis(renotify_ms.into()));
        apply_if_current(&group, token, || notify(&lnk));
    })
}

/// Startup repair off the UI thread: pins of ours left on a grayscale icon (popup open while the
/// app or PC stopped, or a lost taskbar update) get their colour icon back; see `repair_pins`.
pub fn repair_on_start(dir: String, suffix: String, groups: Vec<(String, PathBuf)>) {
    let Some(exe_name) = std::env::current_exe().ok().and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned())) else { return };
    std::thread::spawn(move || {
        let _com = ComGuard::new();
        let Some(dir) = pinned_dir(&dir) else { return };
        repair_pins(&dir, &exe_name, &suffix, &groups, &mut refresh_item);
    });
}
