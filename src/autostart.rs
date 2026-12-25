//! HKCU Run entry that starts the app silently at logon.

use std::path::Path;

use windows::core::PCWSTR;
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::{
    RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ,
};

use crate::config::{AppConfig, AppMeta};
use crate::AppError;

const VALUE_BUF_UNITS: usize = 1024;

/// `"<exe>" <flag>`.
pub fn command_line(exe: &Path, flag: &str) -> String {
    format!("\"{}\" {flag}", exe.display())
}

/// What reconciling must do to the registry.
#[derive(Debug, PartialEq, Eq)]
pub enum Action {
    Nothing,
    Write,
    Remove,
}

pub fn decide(current: Option<&str>, desired: &str, enabled: bool) -> Action {
    match (enabled, current) {
        (true, Some(cur)) if cur.eq_ignore_ascii_case(desired) => Action::Nothing,
        (true, _) => Action::Write,
        (false, Some(_)) => Action::Remove,
        (false, None) => Action::Nothing,
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

pub fn read_value(key: &str, name: &str) -> Option<String> {
    let (key, name) = (wide(key), wide(name));
    let mut buf = [0u16; VALUE_BUF_UNITS];
    let mut bytes = std::mem::size_of_val(&buf) as u32;
    // SAFETY: buffers and the size out-parameter are valid for the call.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            PCWSTR(key.as_ptr()),
            PCWSTR(name.as_ptr()),
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr().cast()),
            Some(&mut bytes),
        )
    };
    if status != ERROR_SUCCESS {
        return None;
    }
    let units = (bytes as usize / 2).saturating_sub(1);
    Some(String::from_utf16_lossy(&buf[..units.min(VALUE_BUF_UNITS)]))
}

pub fn write_value(key: &str, name: &str, data: &str) -> Result<(), AppError> {
    let (key, name, data) = (wide(key), wide(name), wide(data));
    // SAFETY: `data` is NUL-terminated UTF-16 and its byte length is passed.
    let status = unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            PCWSTR(key.as_ptr()),
            PCWSTR(name.as_ptr()),
            REG_SZ.0,
            Some(data.as_ptr().cast()),
            (data.len() * 2) as u32,
        )
    };
    if status == ERROR_SUCCESS { Ok(()) } else { Err(AppError::Storage(format!("registry write failed: {}", status.0))) }
}

pub fn delete_value(key: &str, name: &str) {
    let (key, name) = (wide(key), wide(name));
    // SAFETY: both strings are NUL-terminated; a missing value is harmless.
    unsafe {
        let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, PCWSTR(key.as_ptr()), PCWSTR(name.as_ptr()));
    }
}

/// Makes the registry match `enabled` for the given value name; returns the action taken.
pub fn reconcile_named(meta: &AppMeta, value_name: &str, exe: &Path, enabled: bool) -> Result<Action, AppError> {
    let desired = command_line(exe, &meta.autostart_arg);
    let action = decide(read_value(&meta.registry_run_key, value_name).as_deref(), &desired, enabled);
    match action {
        Action::Write => write_value(&meta.registry_run_key, value_name, &desired)?,
        Action::Remove => delete_value(&meta.registry_run_key, value_name),
        Action::Nothing => {}
    }
    Ok(action)
}

/// Removes legacy Run entries from prior names without touching `current_name`.
pub fn remove_legacy(key: &str, current_name: &str, legacy_names: &[String]) {
    for legacy in legacy_names {
        if !legacy.eq_ignore_ascii_case(current_name) {
            delete_value(key, legacy);
        }
    }
}

/// Reconciles the real entry (`app_name`) with `Settings.RunAtStartup` and removes legacy names.
pub fn reconcile(meta: &AppMeta, exe: &Path, enabled: bool) -> Result<Action, AppError> {
    remove_legacy(&meta.registry_run_key, &meta.app_name, &meta.legacy_autostart_names);
    reconcile_named(meta, &meta.app_name, exe, enabled)
}

fn reconcile_unless(isolated: bool, meta: &AppMeta, exe: &Path, enabled: bool) -> Result<Action, AppError> {
    if isolated {
        return Ok(Action::Nothing);
    }
    reconcile(meta, exe, enabled)
}

/// `reconcile` for the running resident. An isolated test instance (IPC suffix set) shares HKCU with the
/// user's real app, so it leaves the Run key alone.
pub fn reconcile_resident(cfg: &AppConfig, exe: &Path, enabled: bool) -> Result<Action, AppError> {
    reconcile_unless(std::env::var_os(&cfg.ipc.isolate_env).is_some(), &cfg.app, exe, enabled)
}

#[cfg(test)]
#[path = "autostart_tests.rs"]
mod autostart_tests;
