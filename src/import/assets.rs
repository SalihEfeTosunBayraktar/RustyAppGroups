use std::collections::HashMap;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

use zip::ZipArchive;

use super::plan::{Asset, AssetSource};
use super::storage_err;
use crate::AppError;

type Archives = HashMap<PathBuf, ZipArchive<File>>;

fn open_archive(path: &Path) -> Result<ZipArchive<File>, AppError> {
    let file = File::open(path).map_err(|e| storage_err(&format!("open {}", path.display()), e))?;
    ZipArchive::new(file).map_err(|e| storage_err(&format!("read zip {}", path.display()), e))
}

fn read_entry(archive: &mut ZipArchive<File>, entry: &str) -> Result<Vec<u8>, AppError> {
    let mut file = archive.by_name(entry).map_err(|e| storage_err(&format!("zip entry {entry}"), e))?;
    let mut bytes = Vec::with_capacity(file.size() as usize);
    file.read_to_end(&mut bytes).map_err(|e| storage_err(&format!("read zip entry {entry}"), e))?;
    Ok(bytes)
}

/// Bytes of one asset (preview image, or the file to copy).
pub fn read_asset(source: &AssetSource) -> Result<Vec<u8>, AppError> {
    match source {
        AssetSource::File(path) => {
            std::fs::read(path).map_err(|e| storage_err(&format!("read {}", path.display()), e))
        }
        AssetSource::Zip { archive, entry } => read_entry(&mut open_archive(archive)?, entry),
    }
}

fn bytes_for(asset: &Asset, archives: &mut Archives) -> Result<Vec<u8>, AppError> {
    match &asset.from {
        AssetSource::File(_) => read_asset(&asset.from),
        AssetSource::Zip { archive, entry } => {
            if !archives.contains_key(archive) {
                archives.insert(archive.clone(), open_archive(archive)?);
            }
            read_entry(archives.get_mut(archive).expect("just inserted"), entry)
        }
    }
}

/// Copies every asset to its destination; failures are returned as messages, never abort the import.
pub fn copy_assets(assets: &[Asset]) -> Vec<String> {
    let mut archives = Archives::new();
    let mut warnings = Vec::new();
    for asset in assets {
        let result = bytes_for(asset, &mut archives).and_then(|bytes| {
            if let Some(parent) = asset.to.parent() {
                std::fs::create_dir_all(parent).map_err(|e| storage_err("create dir", e))?;
            }
            std::fs::write(&asset.to, bytes).map_err(|e| storage_err(&format!("write {}", asset.to.display()), e))
        });
        if let Err(e) = result {
            warnings.push(e.to_string());
        }
    }
    warnings
}
