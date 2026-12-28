//! Small types of the popup window state.

use windows::Win32::Foundation::LRESULT;

#[derive(Debug, Clone, Default)]
pub struct MenuLabels {
    pub open: String,
    pub new_instance: String,
    pub run_as_admin: String,
    pub open_location: String,
    pub edit_group: String,
    pub launch_all: Option<String>,
    /// Shown when a typed search matches nothing.
    pub no_match: String,
}

#[derive(Debug, Clone, Copy)]
pub struct Drag {
    pub current: usize,
    pub start: (i32, i32),
    pub active: bool,
}

pub enum Handled {
    Default,
    Result(LRESULT),
    Menu { index: usize, x: i32, y: i32 },
}
