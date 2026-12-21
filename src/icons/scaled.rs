use std::path::Path;

use super::bitmap::{fit_size, Bgra};
use super::error::IconError;
use super::service::IconService;

impl IconService {
    /// Icon of `path` (or the `custom` image file when it exists) fitted into a `px` square
    /// with high-quality scaling, ready to draw 1:1.
    pub fn icon_scaled(&self, path: &Path, custom: Option<&Path>, px: u32) -> Result<Bgra, IconError> {
        let full = match self.usable_custom(path, custom) {
            Some(file) => self.load_bitmap(file)?,
            None => {
                let out = self.icon_for(path)?;
                match out.bitmap {
                    Some(bitmap) => (*bitmap).clone(),
                    None => self.load_bitmap(&out.png)?,
                }
            }
        };
        let (w, h) = fit_size(full.width, full.height, px.max(1));
        self.worker.run(self.timeout(), "scale", move |wic| wic.scale(&full, w, h))?
    }
}
