//! Optional named sections inside a group (shelves or columns in the popup). Stored in the
//! unknown-field maps so older files load and round-trip unchanged and AppGroup ignores them:
//! `sections: [{id, name}]` and `sectionStyle` on the group, `section: <id>` on an item.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::group::{Group, PathData};

pub const SECTIONS_KEY: &str = "sections";
pub const SECTION_STYLE_KEY: &str = "sectionStyle";
pub const ITEM_SECTION_KEY: &str = "section";
const COLUMNS_VALUE: &str = "Columns";
const HEX_LEN: usize = 7;

/// Validates and normalizes `#RRGGBB` section colors; rejects anything else.
pub fn normalize_section_color(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    let hex = trimmed.strip_prefix('#').unwrap_or(trimmed);
    if hex.len() == HEX_LEN - 1 && hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Some(format!("#{}", hex.to_ascii_uppercase()));
    }
    None
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Section {
    pub id: u64,
    #[serde(default)]
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
}

/// Shelves stack sections as row bands; columns put them side by side.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SectionStyle {
    #[default]
    Shelves,
    Columns,
}

impl Group {
    /// Sections in display order; a missing or malformed value is empty.
    pub fn sections(&self) -> Vec<Section> {
        self.extra.get(SECTIONS_KEY).and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default()
    }

    /// Stores `sections`; an empty list removes the key and the style.
    pub fn set_sections(&mut self, sections: &[Section]) {
        match serde_json::to_value(sections) {
            Ok(value) if !sections.is_empty() => {
                self.extra.insert(SECTIONS_KEY.to_string(), value);
            }
            _ => {
                self.extra.shift_remove(SECTIONS_KEY);
                self.extra.shift_remove(SECTION_STYLE_KEY);
            }
        }
    }

    pub fn section_style(&self) -> SectionStyle {
        match self.extra.get(SECTION_STYLE_KEY).and_then(Value::as_str) {
            Some(COLUMNS_VALUE) => SectionStyle::Columns,
            _ => SectionStyle::Shelves,
        }
    }

    /// Shelves (the default) removes the key.
    pub fn set_section_style(&mut self, style: SectionStyle) {
        match style {
            SectionStyle::Columns => {
                self.extra.insert(SECTION_STYLE_KEY.to_string(), Value::from(COLUMNS_VALUE));
            }
            SectionStyle::Shelves => {
                self.extra.shift_remove(SECTION_STYLE_KEY);
            }
        }
    }

    /// Appends a section named `name` with a fresh id and returns the id.
    pub fn add_section(&mut self, name: &str) -> u64 {
        let mut list = self.sections();
        let id = list.iter().map(|s| s.id).max().unwrap_or(0) + 1;
        list.push(Section { id, name: name.to_string(), color: None });
        self.set_sections(&list);
        id
    }

    /// Sets or clears the optional `#RRGGBB` color of section `id`.
    pub fn set_section_color(&mut self, id: u64, color: Option<&str>) -> bool {
        let mut list = self.sections();
        let Some(section) = list.iter_mut().find(|s| s.id == id) else { return false };
        let next = color.and_then(normalize_section_color);
        if section.color == next {
            return false;
        }
        section.color = next;
        self.set_sections(&list);
        true
    }

    /// Moves item at `from` into `band` (0 = unnamed, k = `sections[k - 1]`) at `slot` within that band.
    /// When `reorder` is false, only the item's section assignment changes.
    pub fn move_item_to_band(&mut self, sections: &[Section], from: usize, band: usize, slot: usize, reorder: bool) -> bool {
        let Some((key, mut data)) = self.path.get_index(from).map(|(k, v)| (k.clone(), v.clone())) else { return false };
        let target_id = band.checked_sub(1).and_then(|i| sections.get(i).map(|s| s.id));
        let section_changed = data.section() != target_id;
        data.set_section(target_id);
        if !reorder {
            if let Some(existing) = self.path.get_mut(&key) {
                existing.set_section(target_id);
            }
            return section_changed;
        }
        self.path.shift_remove_index(from);
        let insert_at = self.band_insert_index(sections, band, slot);
        self.path.shift_insert(insert_at, key, data);
        section_changed || insert_at != from
    }

    fn band_insert_index(&self, sections: &[Section], band: usize, slot: usize) -> usize {
        let members: Vec<usize> = self
            .path
            .keys()
            .enumerate()
            .filter_map(|(i, k)| (self.section_band(sections, k) == band).then_some(i))
            .collect();
        match members.get(slot) {
            Some(&idx) => idx,
            None => members.last().map_or(self.path.len(), |&idx| idx + 1),
        }
    }

    /// Removes section `id`; its items go back to the unnamed section.
    pub fn remove_section(&mut self, id: u64) {
        let list: Vec<Section> = self.sections().into_iter().filter(|s| s.id != id).collect();
        self.set_sections(&list);
        for data in self.path.values_mut().filter(|d| d.section() == Some(id)) {
            data.set_section(None);
        }
    }

    /// Band of each item path: 0 = unnamed section, k = `sections()[k - 1]` (unknown ids = 0).
    pub fn section_band(&self, sections: &[Section], path: &str) -> usize {
        let id = self.path.get(path).and_then(PathData::section);
        id.and_then(|id| sections.iter().position(|s| s.id == id)).map_or(0, |p| p + 1)
    }
}

impl PathData {
    pub fn section(&self) -> Option<u64> {
        self.extra.get(ITEM_SECTION_KEY).and_then(Value::as_u64)
    }

    /// `None` removes the key.
    pub fn set_section(&mut self, id: Option<u64>) {
        match id {
            Some(id) => {
                self.extra.insert(ITEM_SECTION_KEY.to_string(), Value::from(id));
            }
            None => {
                self.extra.shift_remove(ITEM_SECTION_KEY);
            }
        }
    }
}
