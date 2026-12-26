//! Key based localisation. No visible string is ever hardcoded in Rust.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Language {
    #[default]
    English,
    Spanish,
    Japanese,
}

impl Language {
    pub const ALL: [Language; 3] = [Language::English, Language::Spanish, Language::Japanese];

    pub fn code(self) -> &'static str {
        match self {
            Language::English => "en",
            Language::Spanish => "es",
            Language::Japanese => "ja",
        }
    }

    /// Picks the closest supported language for a system locale such as `es_AR`.
    pub fn from_locale(locale: &str) -> Self {
        match locale.get(..2).map(str::to_ascii_lowercase).as_deref() {
            Some("es") => Language::Spanish,
            Some("ja") => Language::Japanese,
            _ => Language::English,
        }
    }
}

/// Table files per language: interface strings and story/dialogue strings.
pub const FILES: [&str; 2] = ["ui", "story"];

/// All tables loaded at once so the language can be swapped instantly from the options menu.
#[derive(Clone, Debug, Default)]
pub struct Localizer {
    pub language: Language,
    tables: BTreeMap<&'static str, BTreeMap<String, String>>,
}

impl Localizer {
    /// Loads and merges `assets/locales/<code>/*.json` ([`FILES`]): flat objects of `key: text`.
    pub fn load(language: Language) -> anyhow::Result<Self> {
        let mut tables = BTreeMap::new();
        for lang in Language::ALL {
            let mut table = BTreeMap::new();
            for file in FILES {
                let name = format!("locales/{}/{file}.json", lang.code());
                let part: BTreeMap<String, String> =
                    serde_json::from_str(&crate::assets::read_text(&name)?)
                        .map_err(|e| anyhow::anyhow!("{name}: {e}"))?;
                table.extend(part);
            }
            tables.insert(lang.code(), table);
        }
        Ok(Self { language, tables })
    }

    /// Text for `key` in the active language, then English, then the key itself.
    pub fn get<'a>(&'a self, key: &'a str) -> &'a str {
        [self.language.code(), "en"]
            .iter()
            .find_map(|code| self.tables.get(code).and_then(|t| t.get(key)))
            .map_or(key, String::as_str)
    }

    pub fn keys(&self, language: Language) -> impl Iterator<Item = &str> {
        self.tables.get(language.code()).into_iter().flat_map(|t| t.keys().map(String::as_str))
    }

    /// Every character used by any table; the font atlas is built from it.
    pub fn charset(&self) -> std::collections::BTreeSet<char> {
        self.tables.values().flat_map(|t| t.values()).flat_map(|s| s.chars()).collect()
    }
}
