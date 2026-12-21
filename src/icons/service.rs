use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use super::bitmap::Bgra;
use super::cache::{cache_key, png_path, CacheIndex};
use super::error::IconError;
use super::source;
use super::worker::IconWorker;
use crate::config::IconConfig;
use crate::paths::DataPaths;

type Shared = Result<Arc<Bgra>, IconError>;

/// Extracted icon: the cached PNG and, when freshly extracted, its pixels (straight BGRA).
#[derive(Debug, Clone)]
pub struct IconOutput {
    pub png: PathBuf,
    pub bitmap: Option<Arc<Bgra>>,
}

/// Icon extraction with a PNG cache, per-file dedupe and a per-extraction timeout.
pub struct IconService {
    pub(super) worker: IconWorker,
    pub(super) cfg: IconConfig,
    pub(super) paths: DataPaths,
    index: Mutex<CacheIndex>,
    inflight: Mutex<HashMap<PathBuf, Vec<Sender<Shared>>>>,
}

impl IconService {
    pub fn new(cfg: IconConfig, paths: DataPaths) -> Result<Self, IconError> {
        paths.ensure_dirs().map_err(|e| IconError::Cache(e.to_string()))?;
        let index = Mutex::new(CacheIndex::load(&paths.icon_cache_file()));
        Ok(Self { worker: IconWorker::spawn()?, cfg, paths, index, inflight: Mutex::new(HashMap::new()) })
    }

    pub(super) fn timeout(&self) -> Duration {
        Duration::from_millis(u64::from(self.cfg.lock_timeout_ms))
    }

    /// Cached PNG for `path`, extracting and caching it first when needed.
    pub fn icon_for(&self, path: &Path) -> Result<IconOutput, IconError> {
        let key = cache_key(path).ok_or_else(|| IconError::NotFound(path.display().to_string()))?;
        if let Some(png) = self.index.lock().map_err(poisoned)?.get(&key) {
            return Ok(IconOutput { png, bitmap: None });
        }
        let bitmap = self.extract_shared(path)?;
        let png = png_path(&self.paths.icons_dir(), path, &key);
        self.save_png(&bitmap, &png)?;
        let mut index = self.index.lock().map_err(poisoned)?;
        index.insert(key, &png);
        index.save(&self.paths.icon_cache_file(), self.paths.temp_suffix()).map_err(|e| IconError::Cache(e.to_string()))?;
        Ok(IconOutput { png, bitmap: Some(bitmap) })
    }

    /// Runs one extraction; concurrent callers for the same file share the result.
    fn extract_shared(&self, path: &Path) -> Shared {
        let (tx, rx) = mpsc::channel();
        let leader = {
            let mut map = self.inflight.lock().map_err(poisoned)?;
            let waiters = map.entry(path.to_path_buf()).or_default();
            waiters.push(tx);
            waiters.len() == 1
        };
        if leader {
            let (owned, canvas) = (path.to_path_buf(), self.cfg.png_size);
            let label = path.display().to_string();
            let result: Shared = self.remote_icon(path).unwrap_or_else(|| {
                self.worker
                    .run(self.timeout(), &label, move |wic| source::extract(wic, &owned, canvas))
                    .and_then(|r| r)
                    .map(Arc::new)
            });
            let waiters = self.inflight.lock().map_err(poisoned)?.remove(path).unwrap_or_default();
            waiters.iter().for_each(|w| drop(w.send(result.clone())));
        }
        rx.recv_timeout(self.timeout() + self.timeout()).map_err(|_| IconError::Timeout(path.display().to_string()))?
    }

    fn save_png(&self, bitmap: &Bgra, png: &Path) -> Result<(), IconError> {
        let data = bitmap.clone();
        let bytes = self.worker.run(self.timeout(), "encode png", move |wic| wic.encode_png(&data))??;
        std::fs::write(png, bytes).map_err(|e| IconError::Cache(format!("write {}: {e}", png.display())))
    }

    /// Decodes a PNG/ICO/image file on the worker thread.
    pub fn load_bitmap(&self, file: &Path) -> Result<Bgra, IconError> {
        let owned = file.to_path_buf();
        self.worker.run(self.timeout(), &file.display().to_string(), move |wic| wic.decode_file(&owned))?
    }
}

fn poisoned<T>(_: T) -> IconError {
    IconError::Cache("lock poisoned".into())
}
