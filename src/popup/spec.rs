//! What a group asks the popup to look like, with AppGroup's defaults and rules applied.

use crate::model::Group;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LabelMode {
    None,
    Bottom,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeaderPos {
    Top,
    Bottom,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PopupSpec {
    pub title: String,
    pub items: usize,
    pub columns: u32,
    pub header: Option<HeaderPos>,
    /// Card layout; only possible with a header.
    pub card: bool,
    pub labels: LabelMode,
    pub label_size: f32,
    /// Section bands; `None` draws the plain grid.
    pub sections: Option<super::sections::SectionPlan>,
}

impl PopupSpec {
    pub fn from_group(group: &Group) -> Self {
        let labels = match (group.labels_shown(), group.label_position()) {
            (false, _) => LabelMode::None,
            (true, "Right") => LabelMode::Right,
            (true, _) => LabelMode::Bottom,
        };
        let header = group.group_header.then(|| match group.header_position() {
            "Bottom" => HeaderPos::Bottom,
            _ => HeaderPos::Top,
        });
        Self {
            title: group.group_name.clone(),
            items: group.path.len(),
            columns: group.columns().max(1) as u32,
            card: header.is_some() && group.layout() == "Card",
            header,
            labels,
            label_size: group.label_size() as f32,
            sections: None,
        }
    }

    pub fn rows(&self) -> u32 {
        (self.items as u32).div_ceil(self.columns)
    }
}
