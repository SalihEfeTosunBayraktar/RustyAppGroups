//! Release tags compared as numbers.

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version(pub [u32; 3]);

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}.{}", self.0[0], self.0[1], self.0[2])
    }
}

/// `v1.2.3`, `1.2` or `1`; anything else (suffixes, text) is no version.
pub fn parse(tag: &str) -> Option<Version> {
    let text = tag.trim();
    let text = text.strip_prefix(['v', 'V']).unwrap_or(text);
    let mut out = [0u32; 3];
    let mut parts = text.split('.');
    for (i, part) in parts.by_ref().take(out.len()).enumerate() {
        if part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        out[i] = part.parse().ok()?;
    }
    parts.next().is_none().then_some(Version(out))
}

pub fn newer(latest: Version, current: Version) -> bool {
    latest > current
}
