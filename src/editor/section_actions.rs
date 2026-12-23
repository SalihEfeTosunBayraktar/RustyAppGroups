//! Event handling for the unified items & sections pane.

use super::screen::EditorScreen;
use super::sections::{parse_color, section_of};
use super::*;
use crate::forms::Effect;
use crate::model::{normalize_section_color, SectionStyle};
use crate::popup::items::is_alphabetical;
use crate::ui_common::hsv::Hsv;

impl EditorScreen {
    fn toggle_collapse(&mut self, key: Option<u64>) {
        if !self.collapsed.remove(&key) {
            self.collapsed.insert(key);
        }
    }

    /// Applies a section control; `true` when `id` was one.
    pub(super) fn on_section_activate(&mut self, id: Id, option: usize) -> bool {
        match (id, self.page) {
            (ID_SECTION_ADD, _) => {
                self.group.add_section("");
            }
            (ID_SECTION_STYLE, _) => self.group.set_section_style(if option == 1 { SectionStyle::Columns } else { SectionStyle::Shelves }),
            (ID_SECTION_UNSECTIONED_TOGGLE, _) => self.toggle_collapse(None),
            (ID_SECTION_SWATCHES, _) => self.on_section_swatch(option),
            (ID_SECTION_CUSTOM, _) => {
                self.custom_open = !self.custom_open;
                self.sync_custom();
            }
            (ID_ITEM_SECTION, Page::Item(i)) => {
                let sid = option.checked_sub(1).and_then(|p| self.group.sections().get(p).map(|s| s.id));
                if let Some(data) = self.item_mut(i) {
                    data.set_section(sid);
                }
            }
            _ => return self.on_section_row(id),
        }
        true
    }

    fn on_section_swatch(&mut self, option: usize) {
        let Some(sid) = self.color_picker else { return };
        let color = option.checked_sub(1).and_then(|i| self.section_colors.get(i).map(String::as_str));
        self.group.set_section_color(sid, color);
        self.sync_custom();
    }

    /// Points the picker and the code box at the section's color, or at the first preset when it has none.
    fn sync_custom(&mut self) {
        let sections = self.group.sections();
        let own = sections.iter().find(|s| Some(s.id) == self.color_picker).and_then(|s| s.color.clone());
        self.custom_hex = own.clone().unwrap_or_default();
        if let Some(c) = parse_color(own.as_ref().or(self.section_colors.first()).map(String::as_str)) {
            self.custom_hsv = Hsv::from_rgb(c);
        }
    }

    /// Drag in the picker: part 0 sets saturation and value, part 1 the hue.
    pub(super) fn on_section_pick(&mut self, part: usize, x: f32, y: f32) {
        let Some(sid) = self.color_picker else { return };
        let now = self.custom_hsv;
        self.custom_hsv = if part == 0 { Hsv { h: now.h, s: x, v: 1.0 - y } } else { Hsv { h: x, ..now } };
        self.custom_hex = self.custom_hsv.to_hex();
        self.group.set_section_color(sid, Some(&self.custom_hex));
    }

    /// Color code typed in; applied as soon as it is a full `#RRGGBB`.
    pub(super) fn on_section_hex(&mut self, text: String) {
        if let (Some(sid), Some(hex)) = (self.color_picker, normalize_section_color(&text)) {
            self.group.set_section_color(sid, Some(&hex));
            if let Some(c) = parse_color(Some(&hex)) {
                self.custom_hsv = Hsv::from_rgb(c);
            }
        }
        self.custom_hex = text;
    }

    fn on_section_row(&mut self, id: Id) -> bool {
        let Some((index, part)) = section_of(id) else { return false };
        let Some(sid) = self.group.sections().get(index).map(|s| s.id) else { return false };
        match part {
            SECTION_REMOVE => {
                if self.color_picker == Some(sid) {
                    self.color_picker = None;
                }
                self.collapsed.remove(&Some(sid));
                self.group.remove_section(sid);
                true
            }
            SECTION_TOGGLE => {
                self.toggle_collapse(Some(sid));
                true
            }
            SECTION_COLOR => {
                self.color_picker = if self.color_picker == Some(sid) { None } else { Some(sid) };
                self.custom_open = false;
                true
            }
            _ => false,
        }
    }

    /// Moves an item into `band` at `slot`; refreshes grid preview when order changed.
    pub(super) fn on_move_to_band(&mut self, from: usize, band: usize, slot: usize) -> Vec<Effect> {
        let sections = self.group.sections();
        let target_key = band.checked_sub(1).and_then(|i| sections.get(i).map(|s| s.id));
        let slot = if self.collapsed.contains(&target_key) { usize::MAX } else { slot };
        let reorder = !is_alphabetical(&self.group);
        if self.group.move_item_to_band(&sections, from, band, slot, reorder) {
            return self.refresh_preview();
        }
        Vec::new()
    }

    /// Section name typed in; `false` when `id` is not a section name box.
    pub(super) fn on_section_text(&mut self, id: Id, text: String) -> bool {
        let Some((index, SECTION_NAME)) = section_of(id) else { return false };
        let mut list = self.group.sections();
        let Some(section) = list.get_mut(index) else { return false };
        section.name = text;
        self.group.set_sections(&list);
        true
    }

    pub(super) fn on_section_reorder(&mut self, from: usize, to: usize) {
        let mut list = self.group.sections();
        if from < list.len() && to < list.len() && from != to {
            let moved = list.remove(from);
            list.insert(to, moved);
            self.group.set_sections(&list);
        }
    }
}
