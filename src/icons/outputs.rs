use std::path::{Path, PathBuf};

use super::bitmap::Bgra;
use super::error::IconError;
use super::grid::{compose, grid_allowed, max_items};
use super::gray::grayscale;
use super::ico::{build_ico, IcoFrame};
use super::service::IconService;
use super::wic::Wic;

/// ICO bytes: one PNG-encoded 32bpp frame per configured size.
pub fn ico_bytes(wic: &Wic, img: &Bgra, sizes: &[u32]) -> Result<Vec<u8>, IconError> {
    let frames = sizes
        .iter()
        .map(|&size| Ok(IcoFrame { size, png: wic.encode_png(&wic.scale(img, size, size)?)? }))
        .collect::<Result<Vec<_>, IconError>>()?;
    Ok(build_ico(&frames))
}

fn write_file(path: &Path, bytes: &[u8]) -> Result<(), IconError> {
    std::fs::write(path, bytes).map_err(|e| IconError::Cache(format!("write {}: {e}", path.display())))
}

/// Item entry for grid icon rendering: target path plus optional saved custom icon file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GridItem {
    pub path: PathBuf,
    pub custom_icon: Option<PathBuf>,
}

impl GridItem {
    pub fn new(path: impl Into<PathBuf>, custom_icon: Option<&str>) -> Self {
        let custom_icon = custom_icon.map(str::trim).filter(|s| !s.is_empty()).map(PathBuf::from);
        Self { path: path.into(), custom_icon }
    }
}

impl From<PathBuf> for GridItem {
    fn from(path: PathBuf) -> Self {
        Self { path, custom_icon: None }
    }
}

impl IconService {
    // Popup yüklemesiyle aynı öncelik: önce kayıtlı özel ikon, olmazsa hedef dosyadan çıkar
    // Same priority as popup loading: saved custom icon first, fallback to extracting from target
    fn grid_cell_bitmap(&self, item: &GridItem) -> Result<Bgra, IconError> {
        if let Some(custom) = self.usable_custom(&item.path, item.custom_icon.as_deref()) {
            if let Ok(bitmap) = self.load_bitmap(custom) {
                return Ok(bitmap);
            }
        }
        let out = self.icon_for(&item.path)?;
        match out.bitmap {
            Some(bitmap) => Ok((*bitmap).clone()),
            None => self.load_bitmap(&out.png),
        }
    }

    /// Grid icon from the first items (grid 2 = 4, grid 3 = 9 and needs at least 9 items).
    pub fn render_grid(&self, items: &[GridItem], grid: u32) -> Result<Bgra, IconError> {
        if !grid_allowed(grid, items.len(), &self.cfg) {
            return Err(IconError::Empty(format!("grid {grid} needs more items")));
        }
        let icons: Vec<Bgra> = items
            .iter()
            .take(max_items(grid, &self.cfg))
            .filter_map(|item| self.grid_cell_bitmap(item).ok())
            .collect();
        let (cfg, canvas) = (self.cfg.clone(), self.cfg.png_size);
        self.worker.run(self.timeout(), "grid", move |wic| {
            compose(&icons, canvas, &cfg, &mut |b, w, h| wic.scale(b, w, h).ok())
        })
    }

    pub fn write_png(&self, img: &Bgra, file: &Path) -> Result<(), IconError> {
        let data = img.clone();
        let bytes = self.worker.run(self.timeout(), "png", move |wic| wic.encode_png(&data))??;
        write_file(file, &bytes)
    }

    pub fn write_ico(&self, img: &Bgra, file: &Path) -> Result<(), IconError> {
        let (data, sizes) = (img.clone(), self.cfg.ico_sizes.clone());
        let bytes = self.worker.run(self.timeout() * 2, "ico", move |wic| ico_bytes(wic, &data, &sizes))??;
        write_file(file, &bytes)
    }

    /// Grayscale ICO variant (`_bw.ico`) of an icon image.
    pub fn write_bw_ico(&self, img: &Bgra, file: &Path) -> Result<(), IconError> {
        self.write_ico(&grayscale(img, &self.cfg), file)
    }
}
