use std::path::Path;

use indexmap::IndexMap;

use super::atomic::write_atomic;
use super::group::Group;
use crate::AppError;

/// `appgroups.json`: groups keyed by id string, in file order.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GroupStore {
    pub groups: IndexMap<String, Group>,
}

impl GroupStore {
    pub fn from_json_str(source: &str) -> Result<Self, AppError> {
        if source.trim().is_empty() {
            return Ok(Self::default());
        }
        let groups = serde_json::from_str(source)
            .map_err(|e| AppError::Storage(format!("parse appgroups.json: {e}")))?;
        Ok(Self { groups })
    }

    pub fn to_json_string(&self) -> Result<String, AppError> {
        serde_json::to_string_pretty(&self.groups)
            .map_err(|e| AppError::Storage(format!("serialize appgroups.json: {e}")))
    }

    /// A missing file is an empty store.
    pub fn load(path: &Path) -> Result<Self, AppError> {
        match std::fs::read_to_string(path) {
            Ok(text) => Self::from_json_str(text.trim_start_matches('\u{feff}')),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(AppError::Storage(format!("read {}: {e}", path.display()))),
        }
    }

    pub fn save(&self, path: &Path, temp_suffix: &str) -> Result<(), AppError> {
        write_atomic(path, temp_suffix, self.to_json_string()?.as_bytes())
    }

    /// max(existing numeric ids) + 1, or 1 when empty.
    pub fn next_id(&self) -> String {
        let max = self.groups.keys().filter_map(|k| k.parse::<u64>().ok()).max().unwrap_or(0);
        (max + 1).to_string()
    }

    /// Appends a group under a fresh id and returns that id.
    pub fn add(&mut self, group: Group) -> String {
        let id = self.next_id();
        self.groups.insert(id.clone(), group);
        id
    }

    /// Rekeys groups 1..N in current order; ids are never stable.
    pub fn renumber(&mut self) {
        let old = std::mem::take(&mut self.groups);
        self.groups = old.into_values().enumerate().map(|(i, g)| ((i + 1).to_string(), g)).collect();
    }

    pub fn find_by_name(&self, name: &str) -> Option<(&String, &Group)> {
        let wanted = name.to_lowercase();
        self.groups.iter().find(|(_, g)| g.group_name.to_lowercase() == wanted)
    }

    /// True when no other group (ignoring `except_id`) already uses `name`, case-insensitively.
    pub fn is_name_unique(&self, name: &str, except_id: Option<&str>) -> bool {
        match self.find_by_name(name) {
            Some((id, _)) => Some(id.as_str()) == except_id,
            None => true,
        }
    }
}
