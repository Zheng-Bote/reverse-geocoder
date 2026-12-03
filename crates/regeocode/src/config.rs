//! INI configuration loading and URI template rendering.
//!
//! The format and semantics mirror the original C++ `ConfigLoader`: sections
//! describe APIs, the special `[config]` section carries global settings and
//! sections with `type = strategies` are ignored by the loader.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::error::{Error, Result};

/// Configuration of a single API/provider.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ApiConfig {
    /// API name (the INI section name).
    pub name: String,
    /// URI template, rendered with `minijinja` (`{{ latitude }}`, ...).
    pub uri_template: String,
    /// API key passed to the provider.
    pub api_key: String,
    /// Adapter name used to parse the response.
    pub adapter: String,
    /// API type, e.g. `geocoding` or `info`.
    pub r#type: String,
    /// Request timeout in seconds. `0` means no timeout.
    pub timeout: i64,
    /// Daily request limit. `0` means unlimited.
    pub daily_limit: i64,
    /// Optional `Authorization` header template, e.g. `Bearer {{ apikey }}`.
    pub authorization: Option<String>,
}

/// Result of loading a configuration file.
#[derive(Debug, Clone, Default)]
pub struct Configuration {
    /// All API sections, keyed by section name.
    pub apis: HashMap<String, ApiConfig>,
    /// Path of the persistent quota state file.
    pub quota_file_path: String,
}

impl Configuration {
    fn with_defaults() -> Self {
        Self {
            apis: HashMap::new(),
            quota_file_path: "quota_status.json".to_string(),
        }
    }
}

/// Loads a [`Configuration`] from an INI file.
#[derive(Debug, Clone)]
pub struct ConfigLoader {
    ini_path: PathBuf,
}

impl ConfigLoader {
    /// Creates a loader for the given INI path.
    pub fn new(ini_path: impl AsRef<Path>) -> Self {
        Self {
            ini_path: ini_path.as_ref().to_path_buf(),
        }
    }

    /// Loads and parses the INI file.
    pub fn load(&self) -> Result<Configuration> {
        let contents = std::fs::read_to_string(&self.ini_path)
            .map_err(|_| Error::ConfigNotFound(self.ini_path.clone()))?;
        Self::parse(&contents)
    }

    /// Parses INI content without touching the filesystem.
    pub fn parse(contents: &str) -> Result<Configuration> {
        let mut result = Configuration::with_defaults();

        for (section_name, section) in parse_ini(contents) {
            let api_type = section
                .get("type")
                .cloned()
                .unwrap_or_else(|| "geocoding".to_string());

            if section_name == "config" || api_type == "config" {
                if let Some(quota_file) = section.get("quota-file") {
                    result.quota_file_path = strip_quotes(quota_file);
                }
                continue;
            }

            if api_type == "strategies" || api_type == "general" {
                continue;
            }

            let adapter = section
                .get("Adapter")
                .map(|value| strip_quotes(value))
                .unwrap_or_else(|| section_name.clone());

            // `country_info` / `country` are resolved from the bundled
            // countries.json and do not need a URI or API key.
            let is_local_country = adapter == "country_info" || adapter == "country";

            let uri_template = if is_local_country {
                section.get("URI").cloned().unwrap_or_default()
            } else {
                section
                    .get("URI")
                    .ok_or_else(|| Error::MissingUri(section_name.clone()))?
                    .clone()
            };
            let api_key = if is_local_country {
                section.get("API-Key").cloned().unwrap_or_default()
            } else {
                section
                    .get("API-Key")
                    .ok_or_else(|| Error::MissingApiKey(section_name.clone()))?
                    .clone()
            };

            let timeout = section
                .get("timeout")
                .and_then(|value| value.parse::<i64>().ok())
                .unwrap_or(10);

            let daily_limit = section
                .get("daily-limit")
                .and_then(|value| value.parse::<i64>().ok())
                .unwrap_or(0);

            let authorization = section
                .get("Authorization")
                .map(|value| strip_quotes(value));

            let config = ApiConfig {
                name: section_name.clone(),
                uri_template,
                api_key,
                adapter,
                r#type: api_type,
                timeout,
                daily_limit,
                authorization,
            };

            // First section with a given name wins (like `emplace` in C++).
            result.apis.entry(section_name).or_insert(config);
        }

        Ok(result)
    }
}

/// Renders a URI template using the given parameters.
pub fn render_uri(template: &str, params: &Value) -> Result<String> {
    let env = minijinja::Environment::new();
    env.render_str(template, params)
        .map_err(|error| Error::Template(error.to_string()))
}

fn strip_quotes(value: &str) -> String {
    if value.len() >= 2 && value.starts_with('"') && value.ends_with('"') {
        value[1..value.len() - 1].to_string()
    } else {
        value.to_string()
    }
}

type Section = HashMap<String, String>;

/// Minimal INI parser: sections, `key = value`, `#`/`;` comment lines.
fn parse_ini(contents: &str) -> Vec<(String, Section)> {
    let mut sections: Vec<(String, Section)> = Vec::new();
    let mut current: Option<usize> = None;

    for raw_line in contents.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }

        if line.starts_with('[') && line.ends_with(']') {
            let name = line[1..line.len() - 1].trim().to_string();
            sections.push((name, Section::new()));
            current = Some(sections.len() - 1);
            continue;
        }

        if let (Some(index), Some(equals)) = (current, line.find('=')) {
            let key = line[..equals].trim().to_string();
            let value = line[equals + 1..].trim().to_string();
            sections[index].1.insert(key, value);
        }
    }

    sections
}
