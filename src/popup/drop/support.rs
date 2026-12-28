//! The "can this app open these files" decision. Pure; `facts` gathers what Windows knows.

use std::collections::BTreeSet;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Support {
    Can,
    /// The app declares its file types and this is not among them, or it takes no files at all.
    Cannot,
    /// Nothing is known (portable tools): looks as usual and accepts the drop.
    Unknown,
}

/// How an item would receive files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppKind {
    /// Files are appended to the program's arguments.
    Program { exe: String, args: String, dir: Option<String> },
    /// A packaged app, activated for the files.
    Packaged { aumid: String },
    /// Sub-groups, documents, folders, links and shells that would run the file names as commands.
    Refused,
}

#[derive(Debug, Clone, Default)]
pub struct Facts {
    /// Extensions the app says it opens (`.png`); `None` when it says nothing.
    pub declared: Option<BTreeSet<String>>,
    /// Extensions Windows offers this app for.
    pub handles: BTreeSet<String>,
    pub folders: bool,
}

/// What is being dragged: the extensions of the files (empty string: none) and whether a folder is in it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct What {
    pub exts: BTreeSet<String>,
    pub folder: bool,
}

const ANY: &str = "*";

pub fn extension(path: &Path) -> String {
    path.extension().map_or_else(String::new, |e| format!(".{}", e.to_string_lossy().to_lowercase()))
}

impl What {
    pub fn of(paths: &[std::path::PathBuf]) -> Self {
        let mut what = Self::default();
        for path in paths {
            if path.is_dir() {
                what.folder = true;
            } else {
                what.exts.insert(extension(path));
            }
        }
        what
    }
}

fn one(facts: &Facts, ext: &str) -> Support {
    let listed = |set: &BTreeSet<String>| set.contains(ext) || set.contains(ANY);
    if listed(&facts.handles) || facts.declared.as_ref().is_some_and(listed) {
        Support::Can
    } else if facts.declared.is_some() {
        Support::Cannot
    } else {
        Support::Unknown
    }
}

/// The app has to open everything dragged.
pub fn support(kind: &AppKind, facts: &Facts, what: &What) -> Support {
    if *kind == AppKind::Refused {
        return Support::Cannot;
    }
    let folder = what.folder.then_some(if facts.folders { Support::Can } else { Support::Unknown });
    let all: Vec<Support> = what.exts.iter().map(|e| one(facts, e)).chain(folder).collect();
    if all.contains(&Support::Cannot) {
        Support::Cannot
    } else if !all.is_empty() && all.iter().all(|s| *s == Support::Can) {
        Support::Can
    } else {
        Support::Unknown
    }
}
