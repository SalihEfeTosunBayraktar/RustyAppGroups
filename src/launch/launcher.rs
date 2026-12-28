use std::borrow::Cow;
use std::path::Path;

use super::error::LaunchError;
use super::shell_exec::execute;
use crate::config::LaunchConfig;
use crate::group_ops::heal::resolve_for_launch;

/// The folder containing `path`, if it exists on disk (AppsFolder and URLs yield `None`).
pub fn working_dir_for(path: &str) -> Option<String> {
    let parent = Path::new(path).parent()?;
    parent.is_dir().then(|| parent.to_string_lossy().into_owned())
}

/// `path`, or where its app moved after an update when `path` is gone.
fn effective(path: &str) -> Cow<'_, str> {
    resolve_for_launch(path).map_or(Cow::Borrowed(path), Cow::Owned)
}

/// Opens an item with its arguments.
pub fn open(cfg: &LaunchConfig, path: &str, args: &str) -> Result<(), LaunchError> {
    let path = effective(path);
    execute(&cfg.open_verb, &path, args, working_dir_for(&path).as_deref())
}

/// Opens `path` with `args`, started in `dir`.
pub fn open_in(cfg: &LaunchConfig, path: &str, args: &str, dir: &str) -> Result<(), LaunchError> {
    execute(&cfg.open_verb, &effective(path), args, Some(dir))
}

/// Opens an item elevated. A cancelled UAC prompt is not an error.
pub fn run_as_admin(cfg: &LaunchConfig, path: &str, args: &str) -> Result<(), LaunchError> {
    let path = effective(path);
    let result = execute(&cfg.admin_verb, &path, args, working_dir_for(&path).as_deref());
    ignore_cancel(result, cfg.cancelled_code)
}

pub(super) fn ignore_cancel(result: Result<(), LaunchError>, cancelled: u32) -> Result<(), LaunchError> {
    match result {
        Err(e) if e.code() == Some(cancelled) => Ok(()),
        other => other,
    }
}

/// Explorer arguments that select `path`, or the folder itself when it is one.
pub(super) fn location_args(cfg: &LaunchConfig, path: &str) -> Option<String> {
    if path.is_empty() {
        return None;
    }
    let is_dir = Path::new(path).is_dir();
    (!is_dir).then(|| cfg.select_arg.replace("{path}", path))
}

/// Reveals the item in Explorer.
pub fn open_location(cfg: &LaunchConfig, path: &str) -> Result<(), LaunchError> {
    match location_args(cfg, path) {
        Some(args) => execute(&cfg.open_verb, &cfg.explorer_exe, &args, None),
        None => execute(&cfg.open_verb, path, "", None),
    }
}
