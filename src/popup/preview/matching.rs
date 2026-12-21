//! Picks the running windows that belong to an item's app.

use std::path::Path;

use super::target::Target;
use crate::running::RunningApp;

/// One window to preview.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub hwnd: isize,
    pub title: String,
}

fn norm(path: &str) -> String {
    path.trim().replace('/', "\\").to_lowercase()
}

/// Same exe, or the same exe name in a sibling version folder (`app-1.0.9` vs `app-1.0.10`).
fn same_exe(item: &str, running: &str) -> bool {
    let (a, b) = (norm(item), norm(running));
    if a == b {
        return true;
    }
    let (pa, pb) = (Path::new(&a), Path::new(&b));
    let grand = |p: &Path| p.parent().and_then(Path::parent).map(Path::to_path_buf);
    pa.file_name().is_some() && pa.file_name() == pb.file_name() && grand(pa).is_some() && grand(pa) == grand(pb)
}

pub fn same_app(target: &Target, app: &RunningApp) -> bool {
    let by_id = matches!((&target.aumid, &app.aumid), (Some(t), Some(a)) if t.eq_ignore_ascii_case(a));
    let by_exe = target.exe.as_deref().is_some_and(|e| same_exe(e, &app.exe));
    by_id || by_exe
}

/// Windows of `target` in z-order, at most `max`.
pub fn select(target: &Target, windows: &[(isize, RunningApp)], max: usize) -> Vec<Found> {
    if target.is_empty() {
        return Vec::new();
    }
    windows
        .iter()
        .filter(|(_, app)| same_app(target, app))
        .take(max)
        .map(|(hwnd, app)| Found { hwnd: *hwnd, title: app.title.clone() })
        .collect()
}
