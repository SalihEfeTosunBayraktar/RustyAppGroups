//! Group rows of the main window (pure: store + filter -> cards).

use super::{row_id, LIST_GROUPS, ROW_CARD, ROW_EDIT, ROW_MENU};
use crate::config::Locale;
use crate::forms::{Card, Control, Glyph, ImageKey, Leading};
use crate::model::{Group, GroupStore};

/// Store positions of the groups whose name contains `filter` (case-insensitive).
pub fn visible(store: &GroupStore, filter: &str) -> Vec<usize> {
    let needle = filter.trim().to_lowercase();
    store
        .groups
        .values()
        .enumerate()
        .filter(|(_, g)| needle.is_empty() || g.group_name.to_lowercase().contains(&needle))
        .map(|(i, _)| i)
        .collect()
}

/// Up to `max` item icons plus "+N" for the rest.
pub fn item_strip(group: &Group, max: usize, locale: &Locale) -> Control {
    let keys = group.path.iter().take(max).map(|(path, data)| ImageKey::new(path, data.icon.as_deref())).collect();
    let rest = group.path.len().saturating_sub(max);
    let more = (rest > 0).then(|| locale.format("main.more_items", &[("n", &rest.to_string())]));
    Control::Images { keys, more }
}

pub fn group_card(index: usize, group: &Group, locale: &Locale, max_icons: usize, reorder: bool) -> Card {
    let icon = (!group.group_icon.is_empty()).then(|| Leading::Image(ImageKey::new(&group.group_icon, Some(&group.group_icon))));
    Card {
        id: Some(row_id(index, ROW_CARD)),
        leading: Some(icon.unwrap_or(Leading::Glyph(Glyph::Apps))),
        title: group.group_name.clone(),
        desc: locale.format("main.item_count", &[("n", &group.path.len().to_string())]),
        controls: vec![
            item_strip(group, max_icons, locale),
            Control::IconButton { id: row_id(index, ROW_EDIT), glyph: Glyph::Edit },
            Control::IconButton { id: row_id(index, ROW_MENU), glyph: Glyph::More },
        ],
        reorder: reorder.then_some((LIST_GROUPS, index)),
        drag_out: true,
        dim: false,
        ..Card::default()
    }
}
