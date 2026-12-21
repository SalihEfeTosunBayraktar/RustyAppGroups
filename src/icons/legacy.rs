use std::path::Path;

use super::service::IconService;

const LNK_EXT: &str = "lnk";
const NAME_SEPARATOR: char = '_';
const PNG_EXT: &str = "png";
const HASH_HEX_LEN: usize = 16;

/// True for `<file name incl. .lnk>_<16 hex>.png` inside `icons_dir`: the cache file AppGroup
/// wrote for a shortcut. Those PNGs carry the shell's shortcut-arrow overlay at 40 px.
pub fn is_legacy_link_cache(icons_dir: &Path, item: &Path, custom: &Path) -> bool {
    let is_link = item.extension().is_some_and(|e| e.eq_ignore_ascii_case(LNK_EXT));
    let (Some(name), Some(file)) = (item.file_name(), custom.file_name()) else { return false };
    let file = file.to_string_lossy().to_lowercase();
    let prefix = format!("{}{NAME_SEPARATOR}", name.to_string_lossy().to_lowercase());
    let hash = file.strip_prefix(&prefix).and_then(|r| r.strip_suffix(&format!(".{PNG_EXT}")));
    let in_cache = custom.parent().is_some_and(|p| p.to_string_lossy().eq_ignore_ascii_case(&icons_dir.to_string_lossy()));
    is_link && in_cache && hash.is_some_and(|h| h.len() == HASH_HEX_LEN && h.bytes().all(|b| b.is_ascii_hexdigit()))
}

impl IconService {
    /// The saved custom icon when it is a real choice; `None` for an imported legacy link
    /// cache PNG (shortcut overlay), so the icon is extracted from the shortcut instead.
    pub fn usable_custom<'a>(&self, item: &Path, custom: Option<&'a Path>) -> Option<&'a Path> {
        custom.filter(|c| c.is_file() && !is_legacy_link_cache(&self.paths.icons_dir(), item, c))
    }
}
