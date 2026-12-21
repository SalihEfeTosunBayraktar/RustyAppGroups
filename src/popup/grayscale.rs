//! Grayscale pinned-icon swap while the popup is open (`UseGrayscaleIcon`).

use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::icons::IconService;
use crate::shell::com::ComGuard;
use crate::shell::pinned::{find_pinned, pinned_dir, refresh_shell_icons, set_icon};

/// `<dir>\<stem><suffix>` next to the group icon.
pub fn bw_path(icon: &Path, suffix: &str) -> Option<PathBuf> {
    let stem = icon.file_stem()?.to_string_lossy().into_owned();
    Some(icon.with_file_name(format!("{stem}{suffix}")))
}

fn point_pinned(dir: &str, group: &str, icon: &Path) {
    let _com = ComGuard::new();
    let Some(lnk) = pinned_dir(dir).and_then(|d| find_pinned(&d, group)) else { return };
    if set_icon(&lnk, icon).is_ok() {
        refresh_shell_icons();
    }
}

/// Points the pinned shortcut at the grayscale variant, creating it first when missing.
pub fn swap_in(service: Arc<IconService>, dir: String, suffix: String, group: String, icon: PathBuf) {
    std::thread::spawn(move || {
        let Some(bw) = bw_path(&icon, &suffix) else { return };
        if !bw.is_file() {
            let Ok(img) = service.load_bitmap(&icon) else { return };
            if service.write_bw_ico(&img, &bw).is_err() {
                return;
            }
        }
        point_pinned(&dir, &group, &bw);
    });
}

/// Points the pinned shortcut back at the regular group icon.
pub fn restore(dir: String, group: String, icon: PathBuf) {
    std::thread::spawn(move || point_pinned(&dir, &group, &icon));
}
