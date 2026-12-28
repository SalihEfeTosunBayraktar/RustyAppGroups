//! Arguments for a program that splits its command line the usual way (`CommandLineToArgvW`).

use std::path::PathBuf;

/// `arg` as one argument, always quoted.
pub fn quote(arg: &str) -> String {
    let mut out = String::from('"');
    let mut slashes = 0usize;
    for c in arg.chars() {
        match c {
            '\\' => slashes += 1,
            // Backslashes before a quote are doubled, and the quote gets its own
            '"' => {
                out.extend(std::iter::repeat_n('\\', slashes + 1));
                slashes = 0;
            }
            _ => slashes = 0,
        }
        out.push(c);
    }
    // And those before the closing quote
    out.extend(std::iter::repeat_n('\\', slashes));
    out.push('"');
    out
}

/// The item's own arguments as they are, then every file; `None` when Windows could not take it.
pub fn parameters(own: &str, files: &[PathBuf], max: usize) -> Option<String> {
    let mut parts: Vec<String> = Vec::new();
    if !own.trim().is_empty() {
        parts.push(own.trim().to_string());
    }
    for file in files {
        // A name that is not valid text cannot be passed on unchanged
        parts.push(quote(file.to_str()?));
    }
    let all = parts.join(" ");
    (all.encode_utf16().count() <= max).then_some(all)
}
