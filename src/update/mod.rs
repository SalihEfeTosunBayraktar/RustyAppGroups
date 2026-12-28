//! Notice of a new release (Q44), off by default. When on, GitHub's "latest release" is asked at
//! most once a day, sending nothing but the app's name; nothing is downloaded or installed.

mod http;
mod version;

#[cfg(test)]
mod update_tests;

use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::config::UpdateConfig;
use crate::model::write_atomic;
use crate::paths::DataPaths;

pub use http::fetch_latest;
pub use version::{newer, parse, Version};

const SECONDS_PER_HOUR: u64 = 3600;

/// What the last check left behind.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct State {
    /// Seconds since 1970 of the last attempt.
    pub checked: u64,
    /// The newest release seen, e.g. `0.1.5`; empty until one answered.
    #[serde(default)]
    pub latest: String,
}

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// The only gate to the network: never when the setting is off.
pub fn due(enabled: bool, last: Option<u64>, now: u64, interval_hours: u64) -> bool {
    // A time in the future (clock set back) does not block checks for ever
    enabled && last.is_none_or(|t| now < t || now - t >= interval_hours * SECONDS_PER_HOUR)
}

pub fn load(paths: &DataPaths, cfg: &UpdateConfig) -> Option<State> {
    let text = std::fs::read_to_string(paths.root().join(&cfg.cache_file)).ok()?;
    serde_json::from_str(&text).ok()
}

fn save(paths: &DataPaths, cfg: &UpdateConfig, state: &State) {
    if let Ok(text) = serde_json::to_string(state) {
        let _ = write_atomic(&paths.root().join(&cfg.cache_file), paths.temp_suffix(), text.as_bytes());
    }
}

/// Records the attempt first (so a failure is not retried at once), then hands back the work that
/// asks `fetch` and stores its answer; `None` when no check is due.
pub fn begin(
    enabled: bool,
    paths: DataPaths,
    cfg: UpdateConfig,
    now: u64,
    fetch: impl FnOnce(&UpdateConfig) -> Option<String> + Send + 'static,
) -> Option<impl FnOnce() + Send + 'static> {
    let mut state = load(&paths, &cfg).unwrap_or_default();
    let last = (state.checked > 0).then_some(state.checked);
    if !due(enabled, last, now, cfg.interval_hours) {
        return None;
    }
    state.checked = now;
    save(&paths, &cfg, &state);
    Some(move || {
        let Some(found) = fetch(&cfg).and_then(|tag| parse(&tag)) else { return };
        state.latest = found.to_string();
        save(&paths, &cfg, &state);
    })
}

/// The newer release to tell about, when the setting is on.
pub fn available(enabled: bool, paths: &DataPaths, cfg: &UpdateConfig, current: &str) -> Option<String> {
    if !enabled {
        return None;
    }
    let latest = parse(&load(paths, cfg)?.latest)?;
    newer(latest, parse(current)?).then(|| latest.to_string())
}
