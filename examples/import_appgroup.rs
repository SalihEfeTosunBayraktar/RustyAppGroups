//! One-shot import of an existing AppGroup data dir into the RustyAppGroups data dir.
//! Usage: cargo run --release --example import_appgroup -- <path to RustyAppGroups.exe>

use appgroup_rs::config::embedded_app;
use appgroup_rs::import::{self, ImportContext, ImportOptions};
use appgroup_rs::paths::DataPaths;
use std::path::PathBuf;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let exe = PathBuf::from(std::env::args().nth(1).ok_or("missing exe path argument")?);
    let source = import::appgroup::default_appgroup_dir().ok_or("AppGroup data dir not found")?;
    let paths = DataPaths::from_local_appdata(embedded_app().paths.clone())?;
    let plan = import::appgroup::preview_appgroup(&source, &paths)?;
    let names = plan.all_names();
    let ctx = ImportContext { paths: paths.clone(), exe };
    let report = import::apply(&plan, &names, ImportOptions { drop_missing: false }, &ctx)?;
    let keys = import::appgroup_settings::import_settings(&source, &paths)?;
    println!("groups: {}", report.imported.len());
    println!("settings: {keys:?}");
    println!("warnings: {:?}", report.warnings);
    Ok(())
}
