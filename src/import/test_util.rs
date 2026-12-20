//! Shared fixtures for import/backup tests; everything lives in uniquely named temp dirs.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use serde_json::{json, Value};

use super::ImportContext;
use crate::config::embedded_app;
use crate::paths::DataPaths;

static COUNTER: AtomicUsize = AtomicUsize::new(0);

/// A temp directory removed on drop (only the path this struct created).
pub struct TempDir(PathBuf);

impl TempDir {
    pub fn new(tag: &str) -> Self {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!("agrs-{tag}-{}-{n}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub fn data_paths(root: &Path) -> DataPaths {
    DataPaths::new(root, embedded_app().paths.clone())
}

pub fn context(root: &Path) -> ImportContext {
    ImportContext { paths: data_paths(root), exe: std::env::current_exe().unwrap() }
}

/// Writes `Groups\<name>\<name>\<name>_grid.ico|png` with dummy bytes and returns the ico path.
pub fn write_group_files(paths: &DataPaths, name: &str) -> PathBuf {
    let dir = paths.groups_dir().join(name).join(name);
    std::fs::create_dir_all(&dir).unwrap();
    let ico = dir.join(format!("{name}_grid.ico"));
    std::fs::write(&ico, b"ico-bytes").unwrap();
    std::fs::write(dir.join(format!("{name}_grid.png")), b"png-bytes").unwrap();
    ico
}

/// A real file usable as an item path.
pub fn touch(dir: &Path, file: &str) -> PathBuf {
    let path = dir.join(file);
    std::fs::write(&path, b"x").unwrap();
    path
}

pub fn write_json(path: &Path, value: &Value) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, serde_json::to_string_pretty(value).unwrap()).unwrap();
}

pub fn read_json(path: &Path) -> Value {
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// A group JSON object with unknown fields at group and item level.
pub fn group_json(name: &str, icon: &Path, items: &[&Path], cols: i64) -> Value {
    let path: serde_json::Map<String, Value> = items
        .iter()
        .map(|p| (p.to_string_lossy().into_owned(), json!({"tooltip": null, "args": "-x", "icon": null, "futureItemField": [1, 2]})))
        .collect();
    json!({
        "groupName": name, "groupHeader": true, "groupCol": cols,
        "groupIcon": icon.to_string_lossy(), "showLabels": true, "labelSize": 14,
        "labelPosition": "Right", "headerPosition": "Bottom", "layout": "Card",
        "path": path, "showOnTray": true, "sortMode": "Alphabetical",
        "futureGroupField": {"nested": [true, null]}
    })
}
