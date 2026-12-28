//! Launching items: open, run as administrator, open location, Launch All.

mod error;
mod launch_all;
mod launcher;
mod shell_exec;

pub use error::LaunchError;
pub use launch_all::{is_group_shortcut, launch_all, plan_launch_all, LaunchAllReport};
pub use launcher::{open, open_in, open_location, run_as_admin, working_dir_for};

#[cfg(test)]
mod launch_tests;
