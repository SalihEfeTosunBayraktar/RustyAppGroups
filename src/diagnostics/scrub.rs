//! Removes personal values from report lines: user and PC name, group and item names, paths and links.

const HIDDEN: &str = "*";
const HIDDEN_PATH: &str = "<path>";
/// Names this short also occur inside ordinary words.
const MIN_NAME_CHARS: usize = 3;

#[derive(Debug, Clone, Default)]
pub(super) struct Private {
    pub(super) names: Vec<String>,
    /// Our own data files, the only file names that stay visible in a path.
    pub(super) own_files: Vec<String>,
}

impl Private {
    pub(super) fn add_env(mut self) -> Self {
        self.names.extend(["USERNAME", "COMPUTERNAME"].iter().filter_map(|key| std::env::var(key).ok()));
        // Longer names first, so a name inside another one leaves no rest behind
        self.names.sort_by_key(|n| std::cmp::Reverse(n.len()));
        self
    }
}

pub(super) fn scrub(line: &str, private: &Private) -> String {
    let mut out = hide_paths(line, &private.own_files);
    for name in private.names.iter().filter(|n| n.chars().count() >= MIN_NAME_CHARS) {
        out = replace_ignoring_case(&out, name, HIDDEN);
    }
    out
}

/// A path or link runs up to a quote, a `": "` (as in `read C:\x: error`) or the end of the line.
fn hide_paths(line: &str, own_files: &[String]) -> String {
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(start) = path_start(rest) {
        let (before, path) = rest.split_at(start);
        let end = [path.find(['"', '\'']), path.find(": ")].into_iter().flatten().min().unwrap_or(path.len());
        let own = own_files.iter().find(|f| path[..end].to_lowercase().ends_with(&format!("\\{}", f.to_lowercase())));
        out.push_str(before);
        out.push_str(&own.map_or_else(|| HIDDEN_PATH.to_string(), |f| format!("<path {f}>")));
        rest = &path[end..];
    }
    out.push_str(rest);
    out
}

/// The first `C:\`, `C:/`, `\\server`, `scheme://` or `shell:`.
fn path_start(text: &str) -> Option<usize> {
    let drive = text.as_bytes().windows(3).position(|w| w[0].is_ascii_alphabetic() && w[1] == b':' && matches!(w[2], b'\\' | b'/'));
    let link = text.find("://").map(|at| text[..at].rfind(|c: char| !c.is_ascii_alphanumeric()).map_or(0, |i| i + text[i..].chars().next().map_or(1, char::len_utf8)));
    [drive, link, text.find("\\\\"), text.to_ascii_lowercase().find("shell:")].into_iter().flatten().min()
}

/// Ignores case for ASCII letters only, so byte positions stay those of the text.
fn replace_ignoring_case(text: &str, needle: &str, with: &str) -> String {
    let (lower, needle) = (text.to_ascii_lowercase(), needle.to_ascii_lowercase());
    let mut out = String::with_capacity(text.len());
    let mut from = 0;
    while let Some(at) = lower[from..].find(&needle) {
        out.push_str(&text[from..from + at]);
        out.push_str(with);
        from += at + needle.len();
    }
    out.push_str(&text[from..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clean(line: &str) -> String {
        scrub(line, &Private { names: vec!["Zeynep".into(), "Oyunlar".into(), "ab".into()], own_files: vec!["settings.json".into()] })
    }

    #[test]
    fn paths_and_links_are_hidden_up_to_their_end() {
        assert_eq!(clean(r"write C:\Users\x y\Groups\My Name\a.ico: Access is denied. (os error 5)"), "write <path>: Access is denied. (os error 5)");
        assert_eq!(clean(r"open 'D:/a b' failed"), "open '<path>' failed");
        assert_eq!(clean(r"open \\server\share\x: gone"), "open <path>: gone");
        assert_eq!(clean("ş steam://rungameid/1"), "ş <path>");
        assert_eq!(clean(r"start shell:AppsFolder\Vendor!App: error 2"), "start <path>: error 2");
    }

    #[test]
    fn our_own_files_keep_their_name() {
        assert_eq!(clean(r"read C:\Users\Zeynep\AppData\Local\appgroup-rs\settings.json: denied"), "read <path settings.json>: denied");
    }

    #[test]
    fn names_are_hidden_in_any_case() {
        assert_eq!(clean("group OYUNLAR of zeynep, above"), "group * of *, above");
    }
}
