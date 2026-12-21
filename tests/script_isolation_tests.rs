//! Guard (Q26): every script that starts a resident or points LOCALAPPDATA at a temp dir also sets the
//! IPC isolation suffix first, so test instances never reach the user's running app.

use std::path::Path;

use appgroup_rs::config::embedded_app;

const STARTS: [&str; 3] = ["$env:LOCALAPPDATA", "Start-Process $Exe", "ProcessStartInfo]::new($Exe)"];

fn first(text: &str, needles: &[&str]) -> Option<usize> {
    needles.iter().filter_map(|n| text.find(n)).min()
}

#[test]
fn scripts_starting_a_resident_set_the_ipc_suffix_first() {
    let var = format!("$env:{}", embedded_app().ipc.isolate_env);
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts");
    let mut checked = 0;
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|e| !e.eq_ignore_ascii_case("ps1")) {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap();
        let Some(start) = first(&text, &STARTS) else { continue };
        let set = text.find(&format!("{var} =")).unwrap_or_else(|| panic!("{} never sets {var}", path.display()));
        // Helper functions may be defined earlier; the resident itself is started with Start-Process
        let launch = text.find(STARTS[1]).unwrap_or(start.max(set));
        assert!(set <= launch, "{} sets {var} only after starting the app", path.display());
        checked += 1;
    }
    assert!(checked >= 2, "measure.ps1 and measure-click.ps1 are checked");
}
