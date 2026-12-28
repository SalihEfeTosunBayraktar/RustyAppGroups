use serde::Deserialize;

/// `[updates]`: where and how often the newer-release notice asks (only when switched on).
#[derive(Debug, Clone, Deserialize)]
pub struct UpdateConfig {
    pub api_host: String,
    pub api_path: String,
    /// Opened by the button; never taken from the answer.
    pub release_url: String,
    pub interval_hours: u64,
    /// How often the running resident looks whether a day has passed.
    pub tick_minutes: u32,
    pub timeout_ms: i32,
    pub max_bytes: usize,
    pub cache_file: String,
}
