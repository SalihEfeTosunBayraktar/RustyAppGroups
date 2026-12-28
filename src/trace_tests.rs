//! The trace sink writes one `epoch_us pid label` line per mark and nothing when disabled.

use super::*;

#[test]
fn marks_append_lines_with_pid_and_label() {
    let path = std::env::temp_dir().join(format!("agrs-trace-{}.log", std::process::id()));
    std::env::set_var("AGRS_TRACE_TEST", &path);
    init("AGRS_TRACE_TEST");
    mark("first");
    mark_process_start("created");
    let text = std::fs::read_to_string(&path).unwrap();
    let _ = std::fs::remove_file(&path);
    // The sink is global: popup tests running alongside add their own marks
    let lines: Vec<&str> = text.lines().filter(|l| l.ends_with(" first") || l.ends_with(" created")).collect();
    assert_eq!(lines.len(), 2);
    let pid = std::process::id().to_string();
    assert!(lines[0].ends_with(&format!("{pid} first")) || lines[0].contains(&format!(" {pid} first")));
    let created: u64 = lines[1].split(' ').next().unwrap().parse().unwrap();
    assert!(created < now_us(), "process start precedes now");
}
