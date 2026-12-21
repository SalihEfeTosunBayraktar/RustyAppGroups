//! Opt-in timing marks for latency work: one `epoch_us pid label` line per mark appended to the file
//! named by the environment variable from `popup_view.trace_env`. Off (and free) when the variable is unset.

use std::io::Write;
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

use windows::Win32::Foundation::FILETIME;
use windows::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};

/// Seconds between the FILETIME epoch (1601) and the Unix epoch.
const FILETIME_UNIX_OFFSET_S: u64 = 11_644_473_600;
const FILETIME_TICKS_PER_US: u64 = 10;

static SINK: OnceLock<Option<PathBuf>> = OnceLock::new();

/// Reads the sink path from `env_name`; call once at process start.
pub fn init(env_name: &str) {
    SINK.get_or_init(|| std::env::var_os(env_name).map(PathBuf::from));
}

pub fn enabled() -> bool {
    matches!(SINK.get(), Some(Some(_)))
}

fn now_us() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_micros() as u64)
}

fn append(us: u64, label: &str) {
    let Some(Some(path)) = SINK.get() else { return };
    if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(file, "{us} {} {label}", std::process::id());
    }
}

/// Records `label` at the current time.
pub fn mark(label: &str) {
    if enabled() {
        append(now_us(), label);
    }
}

/// Records the moment the OS created this process (includes image load before `main`).
pub fn mark_process_start(label: &str) {
    if !enabled() {
        return;
    }
    let (mut created, mut ignored) = (FILETIME::default(), FILETIME::default());
    // SAFETY: Pseudo handle of our own process and live out-structs.
    let ok = unsafe { GetProcessTimes(GetCurrentProcess(), &mut created, &mut ignored, &mut ignored, &mut ignored) }.is_ok();
    if ok {
        let ticks = (u64::from(created.dwHighDateTime) << 32) | u64::from(created.dwLowDateTime);
        append((ticks / FILETIME_TICKS_PER_US).saturating_sub(FILETIME_UNIX_OFFSET_S * 1_000_000), label);
    }
}

#[cfg(test)]
#[path = "trace_tests.rs"]
mod trace_tests;
