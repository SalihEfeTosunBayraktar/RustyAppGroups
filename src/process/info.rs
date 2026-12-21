//! `--help` and `--version`: print to the calling console (or a redirected stdout) and exit.

use std::io::Write;

use windows::Win32::System::Console::{AttachConsole, GetStdHandle, ATTACH_PARENT_PROCESS, STD_OUTPUT_HANDLE};

use super::cli::Command;
use super::language;
use crate::config::{AppConfig, Locale, Locales};

const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Text for an info command; `None` for every other command.
pub fn text_for(command: &Command, app: &AppConfig, locale: &Locale) -> Option<String> {
    let version = locale.format("settings.about_version", &[("version", VERSION)]);
    match command {
        Command::Version => Some(version),
        Command::Help => {
            let cli = &app.cli;
            let usage = [
                ("silent", &cli.silent_flag),
                ("launch_all", &cli.launch_all_command),
                ("group_name", &cli.group_name_option),
                ("help_flag", &cli.help_flag),
                ("version_flag", &cli.version_flag),
            ]
            .map(|(key, value)| (key, value.as_str()));
            Some(format!("{version}\n\n{}", locale.format("cli.help", &usage)))
        }
        _ => None,
    }
}

/// Prints the text of an info command; `false` when `command` is not one.
pub fn print(command: &Command, app: &AppConfig, locales: &Locales) -> bool {
    let code = language::resolve(&app.app.default_language, &language::system_locale_name());
    let Some(text) = text_for(command, app, locales.pick(code)) else { return false };
    attach_parent_console();
    // A closed pipe or a missing console is not worth reporting
    let _ = writeln!(std::io::stdout(), "{text}");
    true
}

/// A windows-subsystem exe has no console of its own; a redirected stdout is kept as it is.
fn attach_parent_console() {
    // SAFETY: plain handle query and console attach, no pointers involved.
    unsafe {
        let redirected = GetStdHandle(STD_OUTPUT_HANDLE).is_ok_and(|h| !h.is_invalid() && !h.0.is_null());
        if !redirected {
            let _ = AttachConsole(ATTACH_PARENT_PROCESS);
        }
    }
}

#[cfg(test)]
#[path = "info_tests.rs"]
mod info_tests;
