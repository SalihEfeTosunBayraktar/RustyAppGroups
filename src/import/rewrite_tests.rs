use super::*;

#[test]
fn group_names_must_be_plain_file_names() {
    assert!(is_valid_group_name("Code & Creativity"));
    assert!(is_valid_group_name("Launcher's"));
    for bad in ["", " x", "a/b", "..\\x", "a:b", "x.", "q?"] {
        assert!(!is_valid_group_name(bad), "{bad:?}");
    }
}

#[test]
fn rebase_is_case_insensitive_and_rejects_outsiders() {
    let from = Path::new(r"C:\Users\u\AppData\Local\AppGroup");
    let to = Path::new(r"D:\new");
    let got = rebase(r"c:\users\U\appdata\local\appgroup\Icons\a.png", from, to).unwrap();
    assert_eq!(got, Path::new(r"D:\new\Icons\a.png"));
    assert!(rebase(r"C:\Program Files\x.exe", from, to).is_none());
    assert!(rebase(r"C:\Users\u\AppData\Local\AppGroupOther\x", from, to).is_none());
}

#[test]
fn subgroup_links_move_to_the_local_groups_dir() {
    let to = Path::new(r"D:\new\Groups");
    let got = rebase_group_link(r"E:\old\Groups\Dev\Dev.lnk", to).unwrap();
    assert_eq!(got, Path::new(r"D:\new\Groups\Dev\Dev.lnk"));
    assert!(rebase_group_link(r"E:\old\Groups\Dev\Other.lnk", to).is_none());
    assert!(rebase_group_link(r"E:\apps\Dev\Dev.lnk", to).is_none());
    assert!(rebase_group_link(r"E:\old\Groups\Dev\Dev.exe", to).is_none());
}

#[test]
fn shell_uris_are_never_missing() {
    assert!(!is_missing("shell:AppsFolder\\Microsoft.WindowsCalculator_8wekyb3d8bbwe!App"));
    assert!(is_missing(r"Z:\definitely\not\here.exe"));
}

#[test]
fn rewrite_keys_keeps_order_and_values() {
    let mut group = Group::named("g");
    for k in ["a", "b", "c"] {
        group.path.insert(k.into(), PathData { tooltip: Some(k.into()), ..PathData::default() });
    }
    rewrite_keys(&mut group, |k| (k == "b").then(|| "B".to_string()));
    let keys: Vec<_> = group.path.keys().cloned().collect();
    assert_eq!(keys, ["a", "B", "c"]);
    assert_eq!(group.path["B"].tooltip.as_deref(), Some("b"));
}
