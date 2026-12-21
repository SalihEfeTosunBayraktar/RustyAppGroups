use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use windows::core::PCWSTR;
use windows::Win32::System::Com::Urlmon::URLDownloadToFileW;

use std::sync::Arc;

use super::bitmap::Bgra;
use super::cache::hash_hex;
use super::error::IconError;
use super::service::IconService;
use super::source::fit_canvas;
use super::wic::wide;

const URL_ICON_FILE: &str = "iconfile=";
const SCHEMES: [&str; 2] = ["http://", "https://"];
const FILE_PREFIX: &str = "remote_";
const FILE_EXT: &str = "img";
const PART_EXT: &str = "part";

/// The `http(s)://` value of `IconFile=` in the text of an Internet shortcut, if there is one.
pub fn http_icon_url(text: &str) -> Option<String> {
    text.lines().find_map(|line| {
        let line = line.trim();
        let value = line.to_lowercase().starts_with(URL_ICON_FILE).then(|| line[URL_ICON_FILE.len()..].trim())?;
        SCHEMES.iter().any(|s| value.to_lowercase().starts_with(s)).then(|| value.to_string())
    })
}

/// Download target inside the icon cache folder; stable per URL.
pub fn cache_file(dir: &Path, url: &str) -> PathBuf {
    dir.join(format!("{FILE_PREFIX}{}.{FILE_EXT}", hash_hex(url)))
}

/// Downloads `url` into `dest`, giving up after `timeout`; a late finish is abandoned (its
/// thread ends when the OS call returns) and `dest` only ever appears complete.
pub fn download(url: &str, dest: &Path, timeout: Duration) -> Result<(), IconError> {
    let (tx, rx) = mpsc::channel();
    let (url_owned, dest_owned) = (url.to_string(), dest.to_path_buf());
    thread::Builder::new()
        .name("icon-download".into())
        .spawn(move || drop(tx.send(fetch(&url_owned, &dest_owned))))
        .map_err(|e| IconError::Windows(e.to_string()))?;
    rx.recv_timeout(timeout).unwrap_or_else(|_| Err(IconError::Timeout(url.to_string())))
}

fn fetch(url: &str, dest: &Path) -> Result<(), IconError> {
    let part = dest.with_extension(PART_EXT);
    let (from, to) = (wide(url), wide(&part.to_string_lossy()));
    // SAFETY: Both strings are NUL-terminated and outlive the call; no callback is passed.
    unsafe { URLDownloadToFileW(None, PCWSTR(from.as_ptr()), PCWSTR(to.as_ptr()), 0, None) }?;
    std::fs::rename(&part, dest).map_err(|e| IconError::Cache(format!("rename {}: {e}", part.display())))
}

impl IconService {
    /// Icon of an Internet shortcut whose `IconFile=` is an http(s) URL: downloaded once into the
    /// icon cache (config `http_timeout_ms`), then decoded. `None` on any failure so the caller
    /// falls back to the default shortcut icon.
    pub(super) fn remote_icon(&self, path: &Path) -> Option<Result<Arc<Bgra>, IconError>> {
        let url = http_icon_url(&std::fs::read_to_string(path).ok()?)?;
        let file = cache_file(&self.paths.icons_dir(), &url);
        if !file.is_file() {
            download(&url, &file, Duration::from_millis(u64::from(self.cfg.http_timeout_ms))).ok()?;
        }
        let canvas = self.cfg.png_size;
        let decoded = self.worker.run(self.timeout(), &url, move |wic| wic.decode_file(&file).and_then(|b| fit_canvas(wic, &b, canvas)));
        decoded.ok()?.ok().filter(|b| !b.is_blank()).map(|b| Ok(Arc::new(b)))
    }
}

#[cfg(test)]
#[path = "remote_tests.rs"]
mod remote_tests;
