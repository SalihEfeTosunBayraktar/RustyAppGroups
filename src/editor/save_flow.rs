//! Save: validate and write everything through `group_ops::save_group`.

use super::screen::EditorScreen;
use crate::forms::{AppRequest, Effect};
use crate::group_ops::{regenerate_group_icon, save_group, GroupDraft, IconChoice, SaveError, SaveOutcome};
use crate::icons::IconService;

impl EditorScreen {
    fn draft(&self) -> GroupDraft {
        let mut group = self.group.clone();
        group.group_name = group.group_name.trim().to_string();
        GroupDraft { id: self.id.clone(), original_name: self.original_name.clone(), group, icon: self.icon.clone() }
    }

    /// Saves; returns the outcome or sets the error line.
    pub fn try_save(&mut self) -> Option<SaveOutcome> {
        let icons = match IconService::new(self.app.icons.clone(), self.ctx.paths.clone()) {
            Ok(icons) => icons,
            Err(e) => return self.failed(&e.to_string()),
        };
        match save_group(&self.ctx, &icons, &self.draft()) {
            Ok(outcome) => {
                self.error = None;
                Some(outcome)
            }
            Err(SaveError::Invalid(invalid)) => {
                self.error = Some(self.t(invalid.locale_key()));
                None
            }
            Err(SaveError::Failed(e)) => self.failed(&e.to_string()),
        }
    }

    fn failed(&mut self, error: &str) -> Option<SaveOutcome> {
        self.error = Some(self.locale.format("editor.save_failed", &[("error", error)]));
        None
    }

    pub(super) fn save(&mut self) -> Vec<Effect> {
        match self.try_save() {
            Some(_) => vec![Effect::Request(AppRequest::DataChanged), Effect::Close],
            None => Vec::new(),
        }
    }

    /// Rebuilds the active grid icon from current editor items and asks windows to reload bitmaps.
    pub(super) fn regenerate_icon(&mut self) -> Vec<Effect> {
        if !matches!(self.icon, IconChoice::Grid(_)) {
            return Vec::new();
        }
        let icons = match IconService::new(self.app.icons.clone(), self.ctx.paths.clone()) {
            Ok(icons) => icons,
            Err(e) => {
                self.failed(&e.to_string());
                return Vec::new();
            }
        };
        match regenerate_group_icon(&self.ctx, &icons, &self.draft()) {
            Ok(ico) => {
                let path = ico.to_string_lossy().into_owned();
                self.group.group_icon = path.clone();
                self.original_icon = path;
                self.clear_preview();
                self.error = None;
                vec![Effect::ReloadImages, Effect::Request(AppRequest::DataChanged)]
            }
            Err(SaveError::Invalid(invalid)) => {
                self.error = Some(self.t(invalid.locale_key()));
                Vec::new()
            }
            Err(SaveError::Failed(e)) => {
                self.failed(&e.to_string());
                Vec::new()
            }
        }
    }
}
