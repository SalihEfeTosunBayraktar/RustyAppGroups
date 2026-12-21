//! Group icon files: `<Name>_regular|grid|grid3.ico` plus the original image in the hidden folder.

use std::path::{Path, PathBuf};

use super::dirs::io_err;
use crate::config::embedded_app;
use crate::icons::grid::grid_allowed;
use crate::icons::{Bgra, GridItem, IconService};
use crate::popup::grayscale::remove_stale_bw;
use crate::AppError;

const ICO_EXT: &str = "ico";
const PNG_EXT: &str = "png";
/// Files whose icon is extracted instead of decoding the file as an image.
const EXTRACT_EXTS: [&str; 4] = ["exe", "lnk", "url", "dll"];
const REGULAR: &str = "regular";
const GRID2: &str = "grid";
const GRID3: &str = "grid3";
const GRID3_EDGE: u32 = 3;
const GRID2_EDGE: u32 = 2;

/// How the group icon is made.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum IconChoice {
    #[default]
    None,
    /// A regular icon from an image, `.ico` or exe/lnk file.
    Image(PathBuf),
    /// A grid of the first item icons (2 = 2x2, 3 = 3x3).
    Grid(u32),
}

impl IconChoice {
    /// Reads back what an existing `groupIcon` path was made with.
    pub fn from_group_icon(icon: &str) -> Self {
        let stem = Path::new(icon).file_stem().map(|s| s.to_string_lossy().to_lowercase()).unwrap_or_default();
        if icon.is_empty() {
            Self::None
        } else if stem.ends_with(&format!("_{GRID3}")) {
            Self::Grid(GRID3_EDGE)
        } else if stem.ends_with(&format!("_{GRID2}")) {
            Self::Grid(GRID2_EDGE)
        } else {
            Self::Image(PathBuf::from(icon))
        }
    }

    /// Whether saving can produce an icon with `items` items.
    pub fn is_set(&self, items: usize) -> bool {
        match self {
            Self::None => false,
            Self::Image(p) => p.is_file(),
            Self::Grid(n) => grid_allowed(*n, items, &embedded_app().icons),
        }
    }

    fn kind(&self) -> &'static str {
        match self {
            Self::Grid(n) if *n >= GRID3_EDGE => GRID3,
            Self::Grid(_) => GRID2,
            _ => REGULAR,
        }
    }
}

fn ext_of(path: &Path) -> String {
    path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}

fn icon_err(e: impl std::fmt::Display) -> AppError {
    AppError::Storage(format!("group icon: {e}"))
}

fn same_file(a: &Path, b: &Path) -> bool {
    a.to_string_lossy().to_lowercase() == b.to_string_lossy().to_lowercase()
}

fn extracted(icons: &IconService, src: &Path) -> Result<Bgra, AppError> {
    let out = icons.icon_for(src).map_err(icon_err)?;
    match out.bitmap {
        Some(b) => Ok((*b).clone()),
        None => icons.load_bitmap(&out.png).map_err(icon_err),
    }
}

fn write_regular(icons: &IconService, src: &Path, hidden: &Path, base: &str, ico: &Path) -> Result<(), AppError> {
    let ext = ext_of(src);
    if EXTRACT_EXTS.contains(&ext.as_str()) {
        let img = extracted(icons, src)?;
        icons.write_png(&img, &hidden.join(format!("{base}.{PNG_EXT}"))).map_err(icon_err)?;
        return icons.write_ico(&img, ico).map_err(icon_err);
    }
    if ext == ICO_EXT {
        if !same_file(src, ico) {
            std::fs::copy(src, ico).map_err(|e| io_err("copy", src, e))?;
        }
        return Ok(());
    }
    let img = icons.load_bitmap(src).map_err(icon_err)?;
    icons.write_ico(&img, ico).map_err(icon_err)?;
    let original = hidden.join(format!("{base}.{ext}"));
    if !same_file(src, &original) {
        std::fs::copy(src, &original).map_err(|e| io_err("copy", src, e))?;
    }
    Ok(())
}

/// Writes the icon for group `name` into `hidden` and returns the `.ico` path.
/// `items` are the items in display order (used by grid icons).
pub fn write_group_icon(icons: &IconService, choice: &IconChoice, name: &str, hidden: &Path, items: &[GridItem]) -> Result<PathBuf, AppError> {
    let base = format!("{name}_{}", choice.kind());
    let ico = hidden.join(format!("{base}.{ICO_EXT}"));
    match choice {
        IconChoice::None => return Err(icon_err("no icon chosen")),
        IconChoice::Image(src) => write_regular(icons, src, hidden, &base, &ico)?,
        IconChoice::Grid(n) => {
            let img = icons.render_grid(items, *n).map_err(icon_err)?;
            icons.write_png(&img, &hidden.join(format!("{base}.{PNG_EXT}"))).map_err(icon_err)?;
            icons.write_ico(&img, &ico).map_err(icon_err)?;
        }
    }
    remove_stale_bw(&ico, &embedded_app().popup_view.bw_icon_suffix);
    Ok(ico)
}
