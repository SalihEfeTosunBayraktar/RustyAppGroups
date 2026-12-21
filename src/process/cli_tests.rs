use super::*;
use crate::config::embedded_app;

fn run(args: &[&str]) -> Command {
    parse(args.iter().copied(), &embedded_app().cli)
}

#[test]
fn no_args_shows_main() {
    assert_eq!(run(&[]), Command::ShowMain);
}

#[test]
fn group_name_opens_popup() {
    assert_eq!(run(&["My Group"]), Command::OpenGroup("My Group".into()));
}

#[test]
fn silent_flag_wins() {
    assert_eq!(run(&["--silent"]), Command::Silent);
    assert_eq!(run(&["--SILENT"]), Command::Silent);
}

#[test]
fn info_flags_are_recognised() {
    assert_eq!(run(&["--help"]), Command::Help);
    assert_eq!(run(&["--version"]), Command::Version);
}

#[test]
fn edit_group_reads_id() {
    assert_eq!(run(&["EditGroupWindow", "--id=7"]), Command::EditGroup("7".into()));
    assert_eq!(run(&["EditGroupWindow"]), Command::ShowMain);
}

#[test]
fn launch_all_by_name_and_id() {
    assert_eq!(
        run(&["LaunchAll", "--groupName=Dev Tools"]),
        Command::LaunchAllByName("Dev Tools".into())
    );
    assert_eq!(run(&["LaunchAll", "--groupName=\"Dev Tools\""]), Command::LaunchAllByName("Dev Tools".into()));
    assert_eq!(run(&["LaunchAll", "--groupId=3"]), Command::LaunchAllById("3".into()));
    assert_eq!(run(&["LaunchAll"]), Command::ShowMain);
}
