//! Live temporary grid preview generation and cleanup for the editor.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use super::screen::EditorScreen;
use crate::forms::Effect;
use crate::group_ops::save::grid_items;
use crate::group_ops::IconChoice;
use crate::icons::grid::grid_allowed;
use crate::icons::IconService;

const GRID3_EDGE: u32 = 3;
const PREVIEW_PREFIX: &str = "rustyappgroups-preview";
static NEXT_PREVIEW_SEQ: AtomicU64 = AtomicU64::new(1);

fn preview_temp_path() -> PathBuf {
    let seq = NEXT_PREVIEW_SEQ.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!("{PREVIEW_PREFIX}-{}-{seq}.png", std::process::id()))
}

fn remove_file(path: &mut Option<PathBuf>) {
    if let Some(old) = path.take() {
        let _ = std::fs::remove_file(old);
    }
}

impl EditorScreen {
    /// Deletes the active temporary preview PNG if one exists.
    pub(super) fn clear_preview(&mut self) {
        remove_file(&mut self.preview_path);
    }

    fn clear_grid3_error(&mut self, msg: &str) {
        if self.error.as_deref() == Some(msg) {
            self.error = None;
        }
    }

    // Benzersiz geçici PNG yolu ImageStore'un eski önbelleği beklemeden yeni önizlemeyi yüklemesini sağlar
    // Unique temp PNG paths let ImageStore load the updated preview without waiting for cache eviction
    pub(super) fn refresh_preview(&mut self) -> Vec<Effect> {
        let grid3_msg = self.t("dialog.grid3_needs_items");
        let edge = match self.icon {
            IconChoice::Grid(n) => n,
            _ => {
                self.clear_preview();
                self.clear_grid3_error(&grid3_msg);
                return Vec::new();
            }
        };
        if edge >= GRID3_EDGE && !grid_allowed(edge, self.group.path.len(), &self.app.icons) {
            self.clear_preview();
            self.error = Some(grid3_msg);
            return Vec::new();
        }
        self.clear_grid3_error(&grid3_msg);
        if self.group.path.is_empty() {
            self.clear_preview();
            return Vec::new();
        }
        let Ok(icons) = IconService::new(self.app.icons.clone(), self.ctx.paths.clone()) else {
            self.clear_preview();
            return Vec::new();
        };
        let Ok(bitmap) = icons.render_grid(&grid_items(&self.group), edge) else {
            self.clear_preview();
            return Vec::new();
        };
        let next = preview_temp_path();
        if icons.write_png(&bitmap, &next).is_err() {
            self.clear_preview();
            return Vec::new();
        }
        let old = self.preview_path.replace(next);
        if let Some(prev) = old {
            let _ = std::fs::remove_file(prev);
        }
        vec![Effect::ReloadImages]
    }
}
