use std::collections::HashSet;

use super::assets::copy_assets;
use super::plan::{ImportContext, ImportOptions, ImportPlan, ImportReport, ImportedGroup, PlannedGroup};
use super::rewrite::path_text;
use crate::model::GroupStore;
use crate::shell::lnk_write::write_group_shortcut;
use crate::AppError;

const MIN_COLUMNS: i64 = 1;

/// Writes the selected groups (names, case-insensitive) into the data directory and `appgroups.json`.
/// A group with the same name keeps its key and is replaced; others get `max + 1`.
pub fn apply(
    plan: &ImportPlan,
    selected: &[String],
    options: ImportOptions,
    ctx: &ImportContext,
) -> Result<ImportReport, AppError> {
    let wanted: HashSet<String> = selected.iter().map(|n| n.to_lowercase()).collect();
    let mut store = GroupStore::load(&ctx.paths.groups_file())?;
    let mut report = ImportReport::default();
    ctx.paths.ensure_dirs()?;
    for planned in plan.groups.iter().filter(|g| wanted.contains(&g.name.to_lowercase())) {
        import_one(planned, options, ctx, &mut store, &mut report);
    }
    if !report.imported.is_empty() {
        store.save(&ctx.paths.groups_file(), ctx.paths.temp_suffix())?;
    }
    Ok(report)
}

fn import_one(
    planned: &PlannedGroup,
    options: ImportOptions,
    ctx: &ImportContext,
    store: &mut GroupStore,
    report: &mut ImportReport,
) {
    report.warnings.extend(copy_assets(&planned.assets));
    let mut group = planned.group.clone();
    let mut dropped = Vec::new();
    if options.drop_missing {
        for key in &planned.missing_paths {
            if group.path.shift_remove(key).is_some() {
                dropped.push(key.clone());
            }
        }
    }
    if planned.clamp_columns || !dropped.is_empty() {
        let count = group.path.len() as i64;
        if group.group_col.is_some_and(|col| col > count) {
            group.group_col = Some(count.max(MIN_COLUMNS));
        }
    }
    let existing = store.find_by_name(&planned.name).map(|(key, _)| key.clone());
    let key = existing.clone().unwrap_or_else(|| store.next_id());
    // A shortcut key another group already uses is not imported
    if group.shortcut().is_some_and(|s| store.shortcut_owner(s, Some(&key)).is_some()) {
        group.set_shortcut(None);
    }
    store.groups.insert(key.clone(), group);
    write_shortcut(planned, ctx, report);
    report.imported.push(ImportedGroup {
        name: planned.name.clone(),
        key,
        overwritten: existing.is_some(),
        dropped_paths: dropped,
    });
}

fn write_shortcut(planned: &PlannedGroup, ctx: &ImportContext, report: &mut ImportReport) {
    let Some(icon) = planned.shortcut_icon.as_ref().filter(|i| i.exists()) else {
        report.warnings.push(format!("{}: no group icon, shortcut not written", planned.name));
        return;
    };
    if let Err(e) = write_group_shortcut(&ctx.paths.groups_dir(), &planned.name, &ctx.exe, icon) {
        report.warnings.push(format!("{}: {e} ({})", planned.name, path_text(icon)));
    }
}
