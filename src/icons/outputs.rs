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

impl IconService {
    /// Grid icon from the first items (grid 2 = 4, grid 3 = 9 and needs at least 9 items).
    pub fn render_grid(&self, items: &[PathBuf], grid: u32) -> Result<Bgra, IconError> {
        if !grid_allowed(grid, items.len(), &self.cfg) {
            return Err(IconError::Empty(format!("grid {grid} needs more items")));
        }
        let mut icons = Vec::new();
        for item in items.iter().take(max_items(grid, &self.cfg)) {
            let loaded = self.icon_for(item).and_then(|out| match out.bitmap {
                Some(bitmap) => Ok((*bitmap).clone()),
                None => self.load_bitmap(&out.png),
            });
            icons.extend(loaded.ok());
        }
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
