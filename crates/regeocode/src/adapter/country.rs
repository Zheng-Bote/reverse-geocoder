//! Local country data adapter backed by `data/countries.json`.

use std::collections::HashMap;
use std::fs;
use std::path::Path;

use serde_json::{Map, Value};

use crate::error::{Error, Result};

/// Provides country details from a local `countries.json` file.
#[derive(Debug, Clone, Default)]
pub struct CountryAdapter {
    indexed_data: HashMap<String, Value>,
}

impl CountryAdapter {
    /// Loads country data from the given JSON path.
    pub fn new(json_path: impl AsRef<Path>) -> Result<Self> {
        let contents = fs::read_to_string(json_path)?;
        Self::from_json_str(&contents)
    }

    /// Loads the country data bundled with the crate.
    pub fn embedded() -> Result<Self> {
        let mut adapter = Self::from_json_str(include_str!("../../data/countries.json"))?;
        adapter.apply_emoji_flags(include_str!("../../data/emoji_flags.json"))?;
        Ok(adapter)
    }

    /// Parses country data from a JSON string.
    pub fn from_json_str(contents: &str) -> Result<Self> {
        let data: Value = serde_json::from_str(contents)?;
        let countries = data.as_array().ok_or_else(|| {
            Error::Config("Invalid country data format: expected an array.".to_string())
        })?;

        let mut indexed_data = HashMap::new();

        for item in countries {
            let Some(code) = item.get("cca2").and_then(Value::as_str) else {
                continue;
            };
            let code = code.to_uppercase();

            let name = item.get("name");
            let mut entry = Map::new();
            entry.insert(
                "name.common".to_string(),
                Value::String(
                    name.and_then(|name| name.get("common"))
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string(),
                ),
            );
            entry.insert(
                "name.official".to_string(),
                Value::String(
                    name.and_then(|name| name.get("official"))
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string(),
                ),
            );
            entry.insert("cca2".to_string(), Value::String(code.clone()));
            entry.insert(
                "cca3".to_string(),
                Value::String(
                    item.get("cca3")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string(),
                ),
            );
            entry.insert(
                "subregion".to_string(),
                Value::String(
                    item.get("subregion")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string(),
                ),
            );

            let capital = item
                .get("capital")
                .and_then(Value::as_array)
                .and_then(|capitals| capitals.first())
                .cloned()
                .unwrap_or_else(|| Value::String(String::new()));
            entry.insert("capital".to_string(), capital);

            entry.insert(
                "region".to_string(),
                Value::String(
                    item.get("region")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string(),
                ),
            );
            entry.insert(
                "flag".to_string(),
                Value::String(
                    item.get("flag")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string(),
                ),
            );
            entry.insert(
                "flag_url".to_string(),
                Value::String(format!(
                    "https://github.com/lipis/flag-icons/blob/main/flags/4x3/{}.svg",
                    code.to_lowercase()
                )),
            );

            indexed_data.insert(code, Value::Object(entry));
        }

        Ok(Self { indexed_data })
    }

    /// Returns the country entry for an ISO 3166-1 alpha-2 code.
    ///
    /// Unknown codes return an empty JSON object.
    pub fn get_country(&self, country_code: &str) -> Value {
        let target = country_code.to_uppercase();
        self.indexed_data
            .get(&target)
            .cloned()
            .unwrap_or_else(|| Value::Object(Map::new()))
    }

    fn apply_emoji_flags(&mut self, contents: &str) -> Result<()> {
        let flags: HashMap<String, Value> = serde_json::from_str(contents)?;

        for (code, value) in flags {
            let code = code.to_uppercase();
            let Some(entry) = self.indexed_data.get_mut(&code) else {
                continue;
            };
            let Some(object) = entry.as_object_mut() else {
                continue;
            };

            if let Some(unicode) = value.get("emojiUnicode").and_then(Value::as_str) {
                object.insert(
                    "flag_unicode".to_string(),
                    Value::String(unicode.to_string()),
                );
            }

            let flag_missing = object
                .get("flag")
                .and_then(Value::as_str)
                .unwrap_or("")
                .is_empty();
            if flag_missing {
                if let Some(emoji) = value.get("emoji").and_then(Value::as_str) {
                    object.insert("flag".to_string(), Value::String(emoji.to_string()));
                }
            }
        }

        Ok(())
    }
}
