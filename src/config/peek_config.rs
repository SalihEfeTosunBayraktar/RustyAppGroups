//! `[popup_view.peek]` of app.toml: hovering a pinned group button on the taskbar peeks its popup (Q27).

use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
pub struct PeekConfig {
    /// Default of the `EnableTaskbarPeek` setting.
    pub default_enabled: bool,
    /// Cursor rest on the group button before the peek opens.
    pub hover_delay_ms: u32,
    /// Time the peek stays after the cursor left both the button and the popup.
    pub hide_grace_ms: u32,
    /// Cursor poll interval while the cursor is away from every taskbar.
    pub idle_poll_ms: u32,
    /// Cursor poll interval while the cursor is over a taskbar or a peek is shown.
    pub active_poll_ms: u32,
    /// Window classes of the primary and secondary taskbars.
    pub taskbar_classes: Vec<String>,
    /// UI Automation class name of a taskbar app button.
    pub button_class: String,
    /// Prefix of a taskbar button's AutomationId before its AUMID.
    pub automation_id_prefix: String,
    /// Parents walked up from the element under the cursor to reach the button.
    pub max_parent_steps: u32,
    /// Px the known button grows by on each side, so a cursor jittering at its edge stays on it (Q29).
    pub edge_slop_px: i32,
    /// Content fade-out while a peek closes (ms), alongside the normal slide-out (Q29).
    pub hide_fade_ms: u32,
}
