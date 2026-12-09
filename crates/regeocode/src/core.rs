//! Core reverse geocoding logic: quota handling, fallback and batching.

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::time::Duration;

use serde_json::{json, Map, Value};

use crate::adapter::{Adapter, AddressResult, CountryAdapter};
use crate::config::{render_uri, ApiConfig, Configuration};
use crate::error::{Error, Result};
use crate::geonames;
use crate::http::HttpClient;
use crate::quota::QuotaManager;

const VALID_LANGUAGES: &[&str] = &[
    "en", "de", "fr", "es", "it", "ar", "ru", "pt", "nl", "pl", "zh", "zh-CN", "zh-TW", "ja", "ko",
    "tr", "sv", "no", "fi",
];

fn is_valid_language(language: &str) -> bool {
    VALID_LANGUAGES.contains(&language)
}

/// Local language for a country code.
///
/// The bundled GeoNames table (`data/countryInfo.txt`) provides the first,
/// most spoken language of a country: only the primary subtag is used
/// (`de-CH` -> `de`), Chinese keeps its region (`zh-CN`, `zh-TW`). Codes the
/// GeoNames table does not cover (e.g. `AQ`) fall back to the legacy table,
/// and everything else is English.
fn language_from_country(country_code: &str) -> String {
    match geonames::language_for_country(country_code) {
        Some(language) => language.to_string(),
        None => legacy_language_from_country(country_code).to_string(),
    }
}

/// Legacy fixed language table, kept as a fallback for countries the GeoNames
/// table does not cover.
fn legacy_language_from_country(country_code: &str) -> &'static str {
    match country_code.to_lowercase().as_str() {
        "de" | "at" | "ch" => "de",
        "ae" | "sa" | "eg" => "ar",
        "cn" => "zh-CN",
        "tw" => "zh-TW",
        "jp" => "ja",
        "kr" => "ko",
        "fr" => "fr",
        "es" => "es",
        "it" => "it",
        "ru" => "ru",
        "pt" => "pt",
        "nl" => "nl",
        _ => "en",
    }
}

/// Geographic coordinates.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Coordinates {
    /// Latitude in decimal degrees.
    pub latitude: f64,
    /// Longitude in decimal degrees.
    pub longitude: f64,
    /// Optional country code.
    pub country_code: String,
}

impl Coordinates {
    /// Creates coordinates from latitude and longitude.
    pub fn new(latitude: f64, longitude: f64) -> Self {
        Self {
            latitude,
            longitude,
            country_code: String::new(),
        }
    }
}

/// Internal result of an English + local lookup.
struct BilingualResult {
    english: AddressResult,
    local: AddressResult,
    local_language: String,
}

/// Facade that unifies configuration, adapters, quota and HTTP access.
pub struct ReverseGeocoder {
    configs: HashMap<String, ApiConfig>,
    adapters: HashMap<String, Box<dyn Adapter>>,
    http_client: Box<dyn HttpClient>,
    quota_manager: QuotaManager,
    country_adapter: CountryAdapter,
}

impl ReverseGeocoder {
    /// Creates a geocoder from its parts.
    pub fn new(
        configs: HashMap<String, ApiConfig>,
        adapters: Vec<Box<dyn Adapter>>,
        http_client: Box<dyn HttpClient>,
        quota_file_path: impl Into<PathBuf>,
    ) -> Self {
        let mut adapter_map: HashMap<String, Box<dyn Adapter>> = HashMap::new();
        for adapter in adapters {
            adapter_map.insert(adapter.name().to_string(), adapter);
        }

        Self {
            configs,
            adapters: adapter_map,
            http_client,
            quota_manager: QuotaManager::new(quota_file_path),
            country_adapter: CountryAdapter::embedded().unwrap_or_default(),
        }
    }

    /// Creates a geocoder from a loaded [`Configuration`].
    pub fn from_configuration(
        configuration: Configuration,
        adapters: Vec<Box<dyn Adapter>>,
        http_client: Box<dyn HttpClient>,
    ) -> Self {
        Self::new(
            configuration.apis,
            adapters,
            http_client,
            configuration.quota_file_path,
        )
    }

    /// Configured APIs.
    pub fn configs(&self) -> &HashMap<String, ApiConfig> {
        &self.configs
    }

    /// Performs a reverse lookup with a single API.
    pub fn reverse_geocode(
        &self,
        coordinates: &Coordinates,
        api_name: &str,
        language_code: &str,
    ) -> Result<AddressResult> {
        let config = self
            .configs
            .get(api_name)
            .ok_or_else(|| Error::UnknownApi(api_name.to_string()))?;

        if config.adapter == "country_info" {
            // The RestCountries API is retired. Keep the adapter name as a
            // no-op so existing configurations do not fail or hit the network.
            if let Some(adapter) = self.adapters.get("country_info") {
                return adapter.parse_response("");
            }
            return Ok(AddressResult::default());
        }

        if config.adapter == "country" {
            return self
                .local_country_result(config, coordinates)
                .ok_or_else(|| {
                    Error::Config(format!(
                        "adapter '{}' requires a country code (use --country or set API-Key)",
                        config.adapter
                    ))
                });
        }

        if !self
            .quota_manager
            .try_consume(&config.name, config.daily_limit)
        {
            return Err(Error::QuotaExceeded(config.name.clone()));
        }

        let adapter = self
            .adapters
            .get(&config.adapter)
            .ok_or_else(|| Error::UnknownAdapter(config.adapter.clone()))?;

        let country_code = if coordinates.country_code.is_empty() {
            config.api_key.as_str()
        } else {
            coordinates.country_code.as_str()
        };

        let params = json!({
            "latitude": coordinates.latitude,
            "longitude": coordinates.longitude,
            "apikey": config.api_key,
            "lang": language_code,
            "country_code": country_code,
        });

        let url = render_uri(&config.uri_template, &params)?;
        let headers = match &config.authorization {
            Some(template) => vec![("Authorization".to_string(), render_uri(template, &params)?)],
            None => Vec::new(),
        };
        let timeout = Duration::from_secs(if config.timeout > 0 {
            config.timeout as u64
        } else {
            0
        });

        let response = self.http_client.get_with_headers(&url, timeout, &headers)?;
        if !(200..300).contains(&response.status_code) {
            return Err(Error::HttpStatus(response.status_code));
        }

        adapter.parse_response(&response.body)
    }

    /// Resolves the `country` adapter from the bundled `countries.json`.
    /// No network request is made.
    fn local_country_result(
        &self,
        config: &ApiConfig,
        coordinates: &Coordinates,
    ) -> Option<AddressResult> {
        if config.adapter != "country" {
            return None;
        }

        let resolved_code = if coordinates.country_code.is_empty() {
            config.api_key.as_str()
        } else {
            coordinates.country_code.as_str()
        };
        if resolved_code.is_empty() {
            return None;
        }

        let entry = self.country_adapter.get_country(resolved_code);
        let object = entry.as_object()?;
        if object.is_empty() {
            return None;
        }

        let get = |key: &str| {
            object
                .get(key)
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string()
        };

        let name_common = get("name.common");
        let name_official = get("name.official");
        let region = get("region");

        let mut attributes = BTreeMap::new();
        for (key, value) in object {
            if let Some(text) = value.as_str() {
                attributes.insert(key.clone(), text.to_string());
            }
        }
        attributes.insert("name_common".to_string(), name_common.clone());
        attributes.insert("name_official".to_string(), name_official.clone());
        attributes.insert("continents".to_string(), region);

        let cca2 = get("cca2");
        let country_code = if cca2.is_empty() {
            resolved_code.to_uppercase()
        } else {
            cca2
        };

        Some(AddressResult {
            address_english: if name_official.is_empty() {
                name_common.clone()
            } else {
                name_official
            },
            address_local: name_common,
            raw_json: String::new(),
            country_code,
            attributes,
        })
    }

    /// Looks up an address in English and the local language.
    pub fn reverse_geocode_dual_language(
        &self,
        coordinates: &Coordinates,
        api_name: &str,
        user_language: &str,
    ) -> Result<AddressResult> {
        let config = self
            .configs
            .get(api_name)
            .ok_or_else(|| Error::UnknownApi(api_name.to_string()))?;
        let is_info = config.r#type == "info" || config.r#type == "information";

        let bilingual = self.reverse_geocode_bilingual(coordinates, api_name, user_language)?;
        if is_info {
            return Ok(bilingual.local);
        }

        Ok(AddressResult {
            address_english: bilingual.english.address_english,
            address_local: bilingual.local.address_english,
            raw_json: bilingual.english.raw_json,
            country_code: bilingual.english.country_code,
            attributes: bilingual.english.attributes,
        })
    }

    /// Performs the English lookup and then the local-language lookup.
    ///
    /// The local language is the explicit override when it is a valid language,
    /// otherwise it is derived from the country code returned by the English
    /// lookup (e.g. `cn` -> `zh-CN`). If no distinct local language can be
    /// determined, the English result is reused without a second request.
    fn reverse_geocode_bilingual(
        &self,
        coordinates: &Coordinates,
        api_name: &str,
        user_language: &str,
    ) -> Result<BilingualResult> {
        let config = self
            .configs
            .get(api_name)
            .ok_or_else(|| Error::UnknownApi(api_name.to_string()))?;

        if config.r#type == "info" || config.r#type == "information" {
            let language = if user_language.is_empty() {
                "en"
            } else {
                user_language
            };
            let result = self.reverse_geocode(coordinates, api_name, language)?;
            return Ok(BilingualResult {
                english: result.clone(),
                local: result,
                local_language: language.to_string(),
            });
        }

        let english = self.reverse_geocode(coordinates, api_name, "en")?;

        let local_language = if !user_language.is_empty() && is_valid_language(user_language) {
            user_language.to_string()
        } else if !english.country_code.is_empty() {
            language_from_country(&english.country_code)
        } else {
            "en".to_string()
        };

        let local = if local_language == "en" {
            english.clone()
        } else {
            self.reverse_geocode(coordinates, api_name, &local_language)?
        };

        Ok(BilingualResult {
            english,
            local,
            local_language,
        })
    }

    /// Performs a reverse lookup and returns the standardized JSON document.
    pub fn reverse_geocode_json(
        &self,
        coordinates: &Coordinates,
        api_name: &str,
        language_override: &str,
    ) -> Result<Value> {
        let config = self
            .configs
            .get(api_name)
            .ok_or_else(|| Error::UnknownApi(api_name.to_string()))?;
        let api_type = config.r#type.clone();

        let mut root = Map::new();

        if api_type == "geocoding" {
            let BilingualResult {
                english,
                local,
                local_language,
            } = self.reverse_geocode_bilingual(coordinates, api_name, language_override)?;

            root.insert(
                "meta".to_string(),
                json!({
                    "api": api_name,
                    "type": &api_type,
                    "latitude": coordinates.latitude,
                    "longitude": coordinates.longitude,
                    "languages": {
                        "default": "en",
                        "local": &local_language,
                    },
                }),
            );

            root.insert(
                "result".to_string(),
                json!({
                    "address_english": &english.address_english,
                    "address_local": &local.address_english,
                    "country_code": &english.country_code,
                    "details": &english.attributes,
                    "english": {
                        "language": "en",
                        "address": &english.address_english,
                        "country_code": &english.country_code,
                        "details": &english.attributes,
                    },
                    "local": {
                        "language": &local_language,
                        "address": &local.address_english,
                        "country_code": &local.country_code,
                        "details": &local.attributes,
                    },
                }),
            );
        } else {
            let result =
                self.reverse_geocode_dual_language(coordinates, api_name, language_override)?;

            root.insert(
                "meta".to_string(),
                json!({
                    "api": api_name,
                    "type": &api_type,
                    "latitude": coordinates.latitude,
                    "longitude": coordinates.longitude,
                }),
            );
            root.insert(
                "result".to_string(),
                json!({
                    "title": result.address_english,
                    "summary": result.address_local,
                    "country_code": result.country_code,
                    "data": result.attributes,
                }),
            );
        }

        Ok(Value::Object(root))
    }

    /// Tries each API in `priority_list` until one succeeds.
    ///
    /// Returns an error document if every provider fails, matching the
    /// original implementation.
    pub fn reverse_geocode_fallback(
        &self,
        coordinates: &Coordinates,
        priority_list: &[String],
        language_override: &str,
    ) -> Value {
        let mut last_error = Value::Null;

        for api_name in priority_list {
            let clean_name = api_name.trim_matches(' ');
            if clean_name.is_empty() {
                continue;
            }

            match self.reverse_geocode_json(coordinates, clean_name, language_override) {
                Ok(value) => return value,
                Err(error) => {
                    eprintln!(
                        "[Warning] API '{}' failed: {}. Trying next provider...",
                        clean_name, error
                    );
                    last_error = json!({
                        "error": "Provider failed",
                        "provider": clean_name,
                        "details": error.to_string(),
                    });
                }
            }
        }

        json!({
            "error": "All providers failed",
            "last_attempt": last_error,
        })
    }

    /// Resolves many coordinates in parallel.
    pub fn batch_reverse_geocode(
        &self,
        coordinates_list: &[Coordinates],
        priority_list: &[String],
        language_override: &str,
    ) -> Vec<Value> {
        use rayon::prelude::*;

        coordinates_list
            .par_iter()
            .map(|coordinates| {
                self.reverse_geocode_fallback(coordinates, priority_list, language_override)
            })
            .collect()
    }
}
