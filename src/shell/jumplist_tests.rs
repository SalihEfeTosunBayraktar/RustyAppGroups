use super::*;
use std::path::PathBuf;

fn custom_destinations_dir() -> PathBuf {
    PathBuf::from(std::env::var_os("APPDATA").unwrap())
        .join(r"Microsoft\Windows\Recent\CustomDestinations")
}

fn utf16_bytes(text: &str) -> Vec<u8> {
    text.encode_utf16().flat_map(u16::to_le_bytes).collect()
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}

fn any_file_has(needle: &[u8]) -> bool {
    std::fs::read_dir(custom_destinations_dir())
        .map(|dir| dir.flatten().any(|e| std::fs::read(e.path()).is_ok_and(|b| contains(&b, needle))))
        .unwrap_or(false)
}

#[test]
fn task_arguments_follow_the_cli_grammar() {
    let spec = JumpListSpec {
        group_id: "7",
        group_name: "Dev Tools",
        exe: Path::new(r"C:\x\RustyAppGroups.exe"),
        edit_title: "Edit",
        launch_all_title: "All",
    };
    let (edit, all) = task_arguments(&spec);
    assert_eq!(edit, "EditGroupWindow --id=7");
    assert_eq!(all, "LaunchAll --groupName=\"Dev Tools\"");
}

#[test]
fn committed_list_reaches_the_custom_destinations_store_and_is_removed() {
    let name = format!("agrs-jl-probe-{}", std::process::id());
    let edit_title = format!("Edit probe {}", std::process::id());
    let spec = JumpListSpec {
        group_id: "9",
        group_name: &name,
        exe: Path::new(r"C:\Windows\notepad.exe"),
        edit_title: &edit_title,
        launch_all_title: "Launch probe",
    };
    set_group_jumplist(&spec).unwrap();
    let written = any_file_has(&utf16_bytes(&edit_title));
    delete_group_jumplist(&name).unwrap();
    assert!(written, "jump list task title not found in CustomDestinations");
    assert!(!any_file_has(&utf16_bytes(&edit_title)), "probe list was not deleted");
}
