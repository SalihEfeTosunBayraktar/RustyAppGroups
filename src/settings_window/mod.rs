//! Settings window: every setting saved immediately, plus About with the upstream credit.

mod about;
mod bug_report;
mod screen;

#[cfg(test)]
mod bug_report_tests;
#[cfg(test)]
mod settings_tests;

pub use screen::SettingsScreen;

use crate::forms::Id;

const ID_STARTUP: Id = 1;
const ID_TRAY: Id = 2;
const ID_LANGUAGE: Id = 3;
const ID_APP_THEME: Id = 4;
const ID_POPUP_THEME: Id = 5;
const ID_ACCENT: Id = 6;
const ID_WINDOW_ANIM: Id = 7;
const ID_CONTENT_ANIM: Id = 8;
const ID_LAUNCH_ALL: Id = 9;
const ID_UPSTREAM: Id = 11;
const ID_NOTICE: Id = 12;
const ID_HOVER_PREVIEW: Id = 13;
const ID_TASKBAR_PEEK: Id = 14;
const ID_NOTIFY_VERSION: Id = 15;
const ID_RELEASE: Id = 16;
const ID_REPORT: Id = 17;
const ID_REPORT_NOTICE: Id = 18;
const ID_REPORT_SKIP: Id = 19;
const ID_REPORT_CANCEL: Id = 20;
const ID_REPORT_CREATE: Id = 21;
