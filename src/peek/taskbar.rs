//! What is under the cursor on the taskbar: a cheap window-class test, then UI Automation for the button's AUMID.

use windows::Win32::Foundation::{POINT, RECT};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::UI::Accessibility::{CUIAutomation, IUIAutomation, IUIAutomationCacheRequest, IUIAutomationElement, IUIAutomationTreeWalker};
use windows::Win32::UI::Accessibility::{UIA_AutomationIdPropertyId, UIA_BoundingRectanglePropertyId, UIA_ClassNamePropertyId};
use windows::Win32::UI::WindowsAndMessaging::{GetAncestor, GetClassNameW, GetWindowThreadProcessId, WindowFromPoint, GA_ROOT};

use crate::config::PeekConfig;

const CLASS_BUF: usize = 64;

/// What the top-level window under the cursor is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Under {
    Taskbar,
    /// One of this process's popup or preview windows.
    Popup,
    Other,
}

/// Classifies the top-level window under `pt` by class name (and owner for our popups). A few microseconds.
pub fn under_cursor(pt: (i32, i32), taskbar_classes: &[String], popup_classes: &[&str]) -> Under {
    let mut buf = [0u16; CLASS_BUF];
    let mut pid = 0u32;
    // SAFETY: Plain window queries; the buffer and pid outlive the calls.
    let len = unsafe {
        let hwnd = WindowFromPoint(POINT { x: pt.0, y: pt.1 });
        if hwnd.0.is_null() {
            return Under::Other;
        }
        let root = GetAncestor(hwnd, GA_ROOT);
        GetWindowThreadProcessId(root, Some(&mut pid));
        GetClassNameW(root, &mut buf)
    };
    let name = String::from_utf16_lossy(&buf[..len.max(0) as usize]);
    if taskbar_classes.contains(&name) {
        Under::Taskbar
    } else if pid == std::process::id() && popup_classes.contains(&name.as_str()) {
        Under::Popup
    } else {
        Under::Other
    }
}

/// The AUMID in a taskbar button's AutomationId (`"Appid: <aumid>"`).
pub fn aumid_of<'a>(automation_id: &'a str, prefix: &str) -> Option<&'a str> {
    automation_id.strip_prefix(prefix).filter(|s| !s.is_empty())
}

/// A taskbar app button: its AUMID and screen rectangle (px).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Button {
    pub aumid: String,
    pub rect: RECT,
}

/// UI Automation client for taskbar buttons; created on first use (loads UIAutomationCore).
pub struct ButtonProbe {
    uia: IUIAutomation,
    cache: IUIAutomationCacheRequest,
    walker: IUIAutomationTreeWalker,
}

impl ButtonProbe {
    /// COM must be initialised on this thread.
    pub fn new() -> windows::core::Result<Self> {
        // SAFETY: In-process COM object used on this thread only.
        unsafe {
            let uia: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)?;
            let cache = uia.CreateCacheRequest()?;
            for id in [UIA_AutomationIdPropertyId, UIA_ClassNamePropertyId, UIA_BoundingRectanglePropertyId] {
                cache.AddProperty(id)?;
            }
            let walker = uia.RawViewWalker()?;
            Ok(Self { uia, cache, walker })
        }
    }

    /// The taskbar app button under `pt`, walking up a few parents from the hit element.
    pub fn button_at(&self, pt: (i32, i32), cfg: &PeekConfig) -> Option<Button> {
        // SAFETY: Cross-process UIA reads; every element is a live COM reference.
        unsafe {
            let mut el: IUIAutomationElement = self.uia.ElementFromPointBuildCache(POINT { x: pt.0, y: pt.1 }, &self.cache).ok()?;
            for _ in 0..=cfg.max_parent_steps {
                if el.CachedClassName().is_ok_and(|c| c == cfg.button_class.as_str()) {
                    let id = el.CachedAutomationId().ok()?.to_string();
                    let aumid = aumid_of(&id, &cfg.automation_id_prefix)?.to_string();
                    return Some(Button { aumid, rect: el.CachedBoundingRectangle().ok()? });
                }
                el = self.walker.GetParentElementBuildCache(&el, &self.cache).ok()?;
            }
            None
        }
    }
}

/// Whether `pt` lies inside `rect` (right/bottom exclusive).
pub fn contains(rect: &RECT, pt: (i32, i32)) -> bool {
    pt.0 >= rect.left && pt.0 < rect.right && pt.1 >= rect.top && pt.1 < rect.bottom
}
