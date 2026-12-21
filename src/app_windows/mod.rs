//! The resident's form windows: main window, editors, settings and import dialogs.

mod host;

use std::cell::RefCell;
use std::rc::Rc;

pub use host::WindowsHost;

use crate::process::{EditorHost, MainHost};

pub type SharedHost = Rc<RefCell<WindowsHost>>;

/// Router adapter for `ShowMain`.
pub struct MainWin(pub SharedHost);

/// Router adapter for `ShowEdit`.
pub struct EditorWin(pub SharedHost);

impl MainHost for MainWin {
    fn show_main(&mut self) {
        if let Ok(mut host) = self.0.try_borrow_mut() {
            host.show_main();
        }
    }
}

impl EditorHost for EditorWin {
    fn show_editor(&mut self, group_id: &str) {
        if let Ok(mut host) = self.0.try_borrow_mut() {
            host.show_editor(Some(group_id));
        }
    }
}

#[cfg(test)]
mod host_tests;

#[cfg(test)]
mod mem_probe_tests;

#[cfg(test)]
mod timer_tests;
