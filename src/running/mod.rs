//! Apps with a visible top-level window, for the editor's "Add from running apps" picker.

mod aumid;
pub mod names;
mod windows;

#[cfg(test)]
mod running_tests;

use crate::config::PickerConfig;
use crate::shell::com::ComGuard;

const APPS_FOLDER: &str = "shell:AppsFolder\\";

/// One running app (the first window seen for it).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunningApp {
    pub title: String,
    /// Full exe path of the window's process.
    pub exe: String,
    /// AppUserModelID of the window or its package.
    pub aumid: Option<String>,
    /// A packaged (UWP / MSIX) app, launched through `shell:AppsFolder`.
    pub packaged: bool,
}

impl RunningApp {
    /// Dedupe key: the AUMID of packaged apps, else the exe path.
    pub fn key(&self) -> String {
        match (&self.aumid, self.packaged) {
            (Some(id), true) => id.to_lowercase(),
            _ => self.exe.to_lowercase(),
        }
    }

    /// What the picker row shows and the icon is read from.
    pub fn display_path(&self) -> String {
        match (&self.aumid, self.packaged) {
            (Some(id), true) => format!("{APPS_FOLDER}{id}"),
            _ => self.exe.clone(),
        }
    }

    /// Case-insensitive search over title and path.
    pub fn matches(&self, query: &str) -> bool {
        let q = query.trim().to_lowercase();
        q.is_empty() || self.title.to_lowercase().contains(&q) || self.display_path().to_lowercase().contains(&q)
    }
}

/// One entry per app, sorted by title.
pub fn dedupe(apps: Vec<RunningApp>) -> Vec<RunningApp> {
    let mut out: Vec<RunningApp> = Vec::new();
    for app in apps {
        if !out.iter().any(|o| o.key() == app.key()) {
            out.push(app);
        }
    }
    out.sort_by_key(|a| a.title.to_lowercase());
    out
}

/// Running apps of the current desktop, excluding this process, named like Start names them.
pub fn list(cfg: &PickerConfig) -> Vec<RunningApp> {
    let _com = ComGuard::new();
    let named = dedupe(windows::collect(cfg)).into_iter().map(|a| RunningApp { title: names::friendly(&a), ..a });
    dedupe(named.collect())
}

/// Every app window of the current desktop with its handle, in z-order; for hover previews (Q21).
pub fn app_windows(cfg: &PickerConfig) -> Vec<(isize, RunningApp)> {
    let _com = ComGuard::new();
    windows::collect_windows(cfg)
}
