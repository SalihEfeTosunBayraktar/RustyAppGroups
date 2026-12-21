//! Command-line parsing for the pinned shortcut, jump list and autostart entries.

use crate::config::CliConfig;

/// What the process was asked to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// No arguments: show the main window.
    ShowMain,
    /// Autostart: stay resident without showing anything.
    Silent,
    /// `--help`: print the usage and exit.
    Help,
    /// `--version`: print the version and exit.
    Version,
    /// `"<GroupName>"`: open that group's popup.
    OpenGroup(String),
    /// `EditGroupWindow --id=N`.
    EditGroup(String),
    /// `LaunchAll --groupName="X"`.
    LaunchAllByName(String),
    /// `LaunchAll --groupId=N`.
    LaunchAllById(String),
}

/// Parses arguments (without the program name).
pub fn parse<I, S>(args: I, cli: &CliConfig) -> Command
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let args: Vec<String> = args.into_iter().map(|a| a.as_ref().to_string()).collect();
    let Some(first) = args.first() else {
        return Command::ShowMain;
    };
    if args.iter().any(|a| a.eq_ignore_ascii_case(&cli.silent_flag)) {
        return Command::Silent;
    }
    if first.eq_ignore_ascii_case(&cli.help_flag) {
        return Command::Help;
    }
    if first.eq_ignore_ascii_case(&cli.version_flag) {
        return Command::Version;
    }
    if first == &cli.edit_command {
        return option_value(&args, &cli.id_option).map_or(Command::ShowMain, Command::EditGroup);
    }
    if first == &cli.launch_all_command {
        return parse_launch_all(&args, cli);
    }
    Command::OpenGroup(first.clone())
}

fn parse_launch_all(args: &[String], cli: &CliConfig) -> Command {
    if let Some(name) = option_value(args, &cli.group_name_option) {
        return Command::LaunchAllByName(name);
    }
    option_value(args, &cli.group_id_option).map_or(Command::ShowMain, Command::LaunchAllById)
}

fn option_value(args: &[String], prefix: &str) -> Option<String> {
    args.iter()
        .find_map(|a| a.strip_prefix(prefix))
        .map(|v| v.trim_matches('"').to_string())
        .filter(|v| !v.is_empty())
}

#[cfg(test)]
#[path = "cli_tests.rs"]
mod cli_tests;
