use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};

use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

use crate::import::storage_err;
use crate::paths::DataPaths;
use crate::AppError;

const ENTRY_SEPARATOR: &str = "/";

/// What went into the archive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExportSummary {
    pub files: usize,
}

fn files_under(dir: &Path, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
    let mut entries: Vec<_> = std::fs::read_dir(dir)?.collect::<Result<_, _>>()?;
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let path = entry.path();
        if path.is_dir() {
            files_under(&path, out)?;
        } else {
            out.push(path);
        }
    }
    Ok(())
}

fn entry_name(root: &Path, file: &Path) -> String {
    let rel = file.strip_prefix(root).unwrap_or(file);
    rel.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join(ENTRY_SEPARATOR)
}

fn add_file(zip: &mut ZipWriter<File>, name: &str, bytes: &[u8]) -> Result<(), AppError> {
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    zip.start_file(name, options).map_err(|e| storage_err(&format!("zip entry {name}"), e))?;
    zip.write_all(bytes).map_err(|e| storage_err(&format!("zip write {name}"), e))
}

fn write_archive(paths: &DataPaths, temp: &Path) -> Result<ExportSummary, AppError> {
    let file = File::create(temp).map_err(|e| storage_err(&format!("create {}", temp.display()), e))?;
    let mut zip = ZipWriter::new(file);
    let groups_file = paths.groups_file();
    let json = std::fs::read(&groups_file).unwrap_or_else(|_| b"{}".to_vec());
    let json_name = groups_file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    add_file(&mut zip, &json_name, &json)?;
    let mut files = Vec::new();
    if paths.groups_dir().is_dir() {
        files_under(&paths.groups_dir(), &mut files).map_err(|e| storage_err("scan Groups", e))?;
    }
    for path in &files {
        let bytes = std::fs::read(path).map_err(|e| storage_err(&format!("read {}", path.display()), e))?;
        add_file(&mut zip, &entry_name(paths.root(), path), &bytes)?;
    }
    zip.finish().map_err(|e| storage_err("finish zip", e))?;
    Ok(ExportSummary { files: files.len() + 1 })
}

/// Exports `appgroups.json` verbatim and `Groups/**` (forward-slash entry names) to `dest`.
/// Written to a temp file first so a failed export never leaves a half archive at `dest`.
pub fn export_backup(paths: &DataPaths, dest: &Path) -> Result<ExportSummary, AppError> {
    let mut temp = dest.as_os_str().to_owned();
    temp.push(paths.temp_suffix());
    let temp = PathBuf::from(temp);
    let result = write_archive(paths, &temp).and_then(|summary| {
        std::fs::rename(&temp, dest).map_err(|e| storage_err(&format!("replace {}", dest.display()), e))?;
        Ok(summary)
    });
    if result.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    result
}
