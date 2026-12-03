//! Provider adapters.
//!
//! An adapter is responsible for turning a provider's raw JSON response into
//! an [`AddressResult`]. All adapters implement the [`Adapter`] trait and are
//! registered with [`crate::ReverseGeocoder`] by name.

use std::collections::BTreeMap;

use serde_json::Value;

use crate::error::Result;

pub mod bing;
pub mod country;
pub mod country_info;
pub mod geonames_timezone;
pub mod geonames_wikipedia;
pub mod google;
pub mod marea_tides;
pub mod nominatim;
pub mod opencage;
pub mod openweather;
pub mod pollution;
pub mod seaweather;
pub mod tides;

pub use bing::BingAdapter;
pub use country::CountryAdapter;
pub use country_info::CountryInfoAdapter;
pub use geonames_timezone::GeoNamesTimezoneAdapter;
pub use geonames_wikipedia::GeoNamesWikipediaAdapter;
pub use google::GoogleAdapter;
pub use marea_tides::MareaTidesAdapter;
pub use nominatim::NominatimAdapter;
pub use opencage::OpenCageAdapter;
pub use openweather::OpenWeatherAdapter;
pub use pollution::PollutionAdapter;
pub use seaweather::SeaWeatherAdapter;
pub use tides::TidesAdapter;

/// Normalized result of a provider lookup.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AddressResult {
    /// Address/title in English.
    pub address_english: String,
    /// Address/summary in the local language.
    pub address_local: String,
    /// Raw JSON response from the provider.
    pub raw_json: String,
    /// ISO 3166-1 country code.
    pub country_code: String,
    /// Additional provider specific attributes.
    pub attributes: BTreeMap<String, String>,
}

/// Trait implemented by every provider adapter.
pub trait Adapter: Send + Sync {
    /// The adapter name used in configuration (`Adapter = ...`).
    fn name(&self) -> &str;

    /// Parses a raw provider response.
    fn parse_response(&self, response_body: &str) -> Result<AddressResult>;
}

/// Returns the string value for `key`, or an empty string.
pub(crate) fn get_string_safe(value: &Value, key: &str) -> String {
    value
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string()
}

/// Returns the value for `key` as a string, dumping arrays/objects as JSON.
pub(crate) fn get_stringified_safe(value: &Value, key: &str) -> String {
    match value.get(key) {
        Some(Value::String(text)) => text.clone(),
        Some(other) => other.to_string(),
        None => String::new(),
    }
}

/// Formats a floating point number like C++ `std::to_string(double)`.
///
/// `std::to_string` uses `%f`, which produces six decimal places. This is
/// preserved for output compatibility with the original implementation.
pub(crate) fn fmt_double(value: f64) -> String {
    format!("{value:.6}")
}

/// Integer extraction that also accepts floating point JSON numbers.
pub(crate) fn as_i64_lossy(value: &Value) -> Option<i64> {
    value
        .as_i64()
        .or_else(|| value.as_f64().map(|number| number as i64))
}
