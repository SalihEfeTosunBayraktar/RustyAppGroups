use std::collections::BTreeMap;

use crate::AppError;

/// One language: dotted keys ("tray.show") mapped to strings.
#[derive(Debug, Clone, Default)]
pub struct Locale {
    strings: BTreeMap<String, String>,
}

impl Locale {
    pub fn from_toml_str(source: &str) -> Result<Self, AppError> {
        let value: toml::Value = toml::from_str(source)
            .map_err(|err| AppError::Config(format!("failed to parse locale: {err}")))?;
        let mut strings = BTreeMap::new();
        flatten("", &value, &mut strings);
        Ok(Self { strings })
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.strings.get(key).map(String::as_str)
    }

    pub fn keys(&self) -> impl Iterator<Item = &String> {
        self.strings.keys()
    }

    /// Looks up `key` and substitutes `{name}` placeholders.
    pub fn format(&self, key: &str, args: &[(&str, &str)]) -> String {
        let mut text = self.get(key).unwrap_or(key).to_string();
        for (name, value) in args {
            text = text.replace(&format!("{{{name}}}"), value);
        }
        text
    }
}

fn flatten(prefix: &str, value: &toml::Value, out: &mut BTreeMap<String, String>) {
    match value {
        toml::Value::Table(table) => {
            for (key, inner) in table {
                let path = if prefix.is_empty() { key.clone() } else { format!("{prefix}.{key}") };
                flatten(&path, inner, out);
            }
        }
        toml::Value::String(text) => {
            out.insert(prefix.to_string(), text.clone());
        }
        _ => {}
    }
}

/// Both shipped languages.
#[derive(Debug, Clone)]
pub struct Locales {
    pub en: Locale,
    pub tr: Locale,
}

impl Locales {
    /// Picks a locale by language code ("tr", "en", anything else falls back to English).
    pub fn pick(&self, code: &str) -> &Locale {
        if code.eq_ignore_ascii_case("tr") { &self.tr } else { &self.en }
    }
}
