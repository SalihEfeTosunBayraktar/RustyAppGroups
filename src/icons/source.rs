use std::path::Path;

use super::bitmap::{fit_size, Bgra};
use super::error::IconError;
use super::shellicon::{from_location, jumbo, shell_item_image};
use super::wic::Wic;
use crate::shell::lnk::{read_lnk, LnkInfo};

const APPS_FOLDER_PREFIX: &str = "shell:appsfolder\\";
const IMAGE_EXTS: [&str; 8] = ["png", "jpg", "jpeg", "bmp", "gif", "ico", "tif", "tiff"];
const LNK_EXT: &str = "lnk";
const URL_EXT: &str = "url";
const URL_ICON_FILE: &str = "iconfile=";
const URL_ICON_INDEX: &str = "iconindex=";

fn ext_of(path: &Path) -> String {
    path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}

/// Extracts the best icon for `path` as a square canvas of `canvas` px.
pub fn extract(wic: &Wic, path: &Path, canvas: u32) -> Result<Bgra, IconError> {
    if !path.exists() {
        return Err(IconError::NotFound(path.display().to_string()));
    }
    let ext = ext_of(path);
    let raw = if path.is_dir() {
        jumbo(wic, path)
    } else if ext == LNK_EXT {
        from_lnk(wic, path, canvas)
    } else if ext == URL_EXT {
        from_url(wic, path, canvas)
    } else if IMAGE_EXTS.contains(&ext.as_str()) {
        wic.decode_file(path)
    } else {
        jumbo(wic, path).or_else(|_| from_location(wic, &path.to_string_lossy(), 0, canvas))
    }?;
    if raw.is_blank() {
        return Err(IconError::Empty(path.display().to_string()));
    }
    fit_canvas(wic, &raw, canvas)
}

/// Scales into a transparent `canvas` square keeping aspect ratio, centred.
pub fn fit_canvas(wic: &Wic, src: &Bgra, canvas: u32) -> Result<Bgra, IconError> {
    if src.width == canvas && src.height == canvas {
        return Ok(src.clone());
    }
    let (w, h) = fit_size(src.width, src.height, canvas);
    let scaled = wic.scale(src, w, h)?;
    let mut out = Bgra::transparent(canvas, canvas);
    out.blend(&scaled, (canvas - w) / 2, (canvas - h) / 2);
    Ok(out)
}

fn from_lnk(wic: &Wic, path: &Path, canvas: u32) -> Result<Bgra, IconError> {
    let info = read_lnk(path)?;
    let by_item = |name: &str| shell_item_image(wic, name, canvas);
    if info.args.to_lowercase().starts_with(APPS_FOLDER_PREFIX) {
        // UWP / packaged app: the shell item already resolves the package logo.
        return by_item(info.args.trim()).or_else(|_| by_item(&path.to_string_lossy()));
    }
    lnk_location(wic, &info, canvas)
        .or_else(|| lnk_target(wic, &info))
        .map_or_else(|| by_item(&path.to_string_lossy()), Ok)
}

fn lnk_location(wic: &Wic, info: &LnkInfo, canvas: u32) -> Option<Bgra> {
    let file = expand_env(&info.icon_path);
    if file.is_empty() || !Path::new(&file).exists() {
        return None;
    }
    if IMAGE_EXTS.contains(&ext_of(Path::new(&file)).as_str()) {
        return wic.decode_file(Path::new(&file)).ok();
    }
    from_location(wic, &file, info.icon_index, canvas).ok().filter(|b| !b.is_blank())
}

fn lnk_target(wic: &Wic, info: &LnkInfo) -> Option<Bgra> {
    let target = expand_env(&info.target);
    (!target.is_empty() && Path::new(&target).exists())
        .then(|| jumbo(wic, Path::new(&target)).ok())
        .flatten()
        .filter(|b| !b.is_blank())
}

/// Internet shortcut: local `IconFile=` only (http download is not implemented).
fn from_url(wic: &Wic, path: &Path, canvas: u32) -> Result<Bgra, IconError> {
    let bytes = std::fs::read(path).map_err(|e| IconError::NotFound(e.to_string()))?;
    let text = String::from_utf8_lossy(&bytes);
    let value = |key: &str| text.lines().find_map(|l| l.trim().to_lowercase().starts_with(key).then(|| l.trim()[key.len()..].trim().to_string()));
    let index = value(URL_ICON_INDEX).and_then(|v| v.parse().ok()).unwrap_or(0);
    let local = value(URL_ICON_FILE).map(|f| expand_env(&f)).filter(|f| Path::new(f).is_file());
    match local {
        Some(file) if IMAGE_EXTS.contains(&ext_of(Path::new(&file)).as_str()) => wic.decode_file(Path::new(&file)),
        Some(file) => from_location(wic, &file, index, canvas),
        None => jumbo(wic, path),
    }
}

/// Expands `%VAR%` references using the process environment.
pub fn expand_env(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(start) = rest.find('%') {
        out.push_str(&rest[..start]);
        let tail = &rest[start + 1..];
        match tail.find('%').and_then(|end| std::env::var(&tail[..end]).ok().map(|v| (end, v))) {
            Some((end, value)) => {
                out.push_str(&value);
                rest = &tail[end + 1..];
            }
            None => {
                out.push('%');
                rest = tail;
            }
        }
    }
    out.push_str(rest);
    out
}
