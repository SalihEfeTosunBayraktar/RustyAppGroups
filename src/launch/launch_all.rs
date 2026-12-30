use std::path::Path;
use std::thread;

use super::error::LaunchError;
use super::launcher::open;
use crate::config::{AppConfig, LaunchConfig};
use crate::diagnostics::{item_kind, note};
use crate::model::Group;
use crate::shell::com::ComGuard;
use crate::shell::lnk::read_lnk;

const LNK_EXTENSION: &str = "lnk";

/// One entry per launched item, in group order.
pub struct LaunchAllReport {
    pub results: Vec<(String, Result<(), LaunchError>)>,
}

/// True when the description marks the shortcut as an AppGroup subgroup.
pub fn is_group_shortcut(description: &str, suffix: &str) -> bool {
    description.to_lowercase().ends_with(&suffix.to_lowercase())
}

/// Items to launch: everything except subgroup shortcuts, as `(path, args)`.
pub fn plan_launch_all(group: &Group, is_subgroup: impl Fn(&str) -> bool) -> Vec<(String, String)> {
    group
        .path
        .iter()
        .filter(|(path, _)| !is_subgroup(path))
        .map(|(path, data)| (path.clone(), data.args.clone().unwrap_or_default()))
        .collect()
}

fn subgroup_check(path: &str, suffix: &str) -> bool {
    let is_lnk = Path::new(path).extension().is_some_and(|e| e.eq_ignore_ascii_case(LNK_EXTENSION));
    is_lnk && read_lnk(Path::new(path)).is_ok_and(|info| is_group_shortcut(&info.description, suffix))
}

/// Launches every item of `group` in parallel, skipping subgroup shortcuts.
pub fn launch_all(config: &AppConfig, group: &Group) -> LaunchAllReport {
    let plan = {
        let _com = ComGuard::new();
        plan_launch_all(group, |p| subgroup_check(p, &config.app.group_shortcut_suffix))
    };
    let cfg: &LaunchConfig = &config.launch;
    let results: Vec<(String, Result<(), LaunchError>)> = thread::scope(|scope| {
        let handles: Vec<_> = plan
            .iter()
            .map(|(path, args)| (path.clone(), scope.spawn(move || open(cfg, path, args))))
            .collect();
        handles
            .into_iter()
            .map(|(path, h)| (path, h.join().unwrap_or(Err(LaunchError::EmptyPath))))
            .collect()
    });
    for (path, error) in results.iter().filter_map(|(p, r)| Some((p, r.as_ref().err()?))) {
        note(&format!("launch all, an item ({}): {error}", item_kind(path)));
    }
    LaunchAllReport { results }
}
