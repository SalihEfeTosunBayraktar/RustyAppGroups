use std::env;
use std::path::{Path, PathBuf};

use crate::config::PathNames;
use crate::AppError;

const LOCAL_APPDATA_VAR: &str = "LOCALAPPDATA";

/// Locations under the data directory; the root is injectable for tests.
#[derive(Debug, Clone)]
pub struct DataPaths {
    root: PathBuf,
    names: PathNames,
}

impl DataPaths {
    pub fn new(root: impl Into<PathBuf>, names: PathNames) -> Self {
        Self { root: root.into(), names }
    }

    /// `%LOCALAPPDATA%\<data_dir_name>`.
    pub fn from_local_appdata(names: PathNames) -> Result<Self, AppError> {
        let base = env::var_os(LOCAL_APPDATA_VAR)
            .ok_or_else(|| AppError::Storage(format!("{LOCAL_APPDATA_VAR} is not set")))?;
        let root = PathBuf::from(base).join(&names.data_dir_name);
        Ok(Self::new(root, names))
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn groups_dir(&self) -> PathBuf {
        self.root.join(&self.names.groups_dir)
    }

    pub fn icons_dir(&self) -> PathBuf {
        self.root.join(&self.names.icons_dir)
    }

    pub fn start_shortcuts_dir(&self) -> PathBuf {
        self.root.join(&self.names.start_shortcuts_dir)
    }

    pub fn groups_file(&self) -> PathBuf {
        self.root.join(&self.names.groups_file)
    }

    pub fn settings_file(&self) -> PathBuf {
        self.root.join(&self.names.settings_file)
    }

    pub fn icon_cache_file(&self) -> PathBuf {
        self.root.join(&self.names.icon_cache_file)
    }

    pub fn temp_suffix(&self) -> &str {
        &self.names.temp_suffix
    }

    /// Creates the root and the three data folders.
    pub fn ensure_dirs(&self) -> Result<(), AppError> {
        for dir in [self.groups_dir(), self.icons_dir(), self.start_shortcuts_dir()] {
            std::fs::create_dir_all(&dir)
                .map_err(|e| AppError::Storage(format!("create {}: {e}", dir.display())))?;
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "paths_tests.rs"]
mod paths_tests;
