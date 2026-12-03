//! Nominatim (OpenStreetMap) reverse geocoding adapter.

use serde_json::Value;

use super::{get_string_safe, Adapter, AddressResult};
use crate::error::Result;

/// Adapter for the Nominatim reverse geocoding API.
pub struct NominatimAdapter;

impl Adapter for NominatimAdapter {
    fn name(&self) -> &str {
        "nominatim"
    }

    fn parse_response(&self, response_body: &str) -> Result<AddressResult> {
        let json: Value = serde_json::from_str(response_body)?;

        let mut result = AddressResult {
            raw_json: response_body.to_string(),
            ..Default::default()
        };

        result.address_english = get_string_safe(&json, "display_name");
        result.address_local = result.address_english.clone();

        if let Some(address) = json.get("address").filter(|value| value.is_object()) {
            result.country_code = get_string_safe(address, "country_code");
            result
                .attributes
                .insert("country".to_string(), get_string_safe(address, "country"));
            result
                .attributes
                .insert("state".to_string(), get_string_safe(address, "state"));

            let city = if address.get("city").is_some() {
                get_string_safe(address, "city")
            } else if address.get("town").is_some() {
                get_string_safe(address, "town")
            } else if address.get("village").is_some() {
                get_string_safe(address, "village")
            } else {
                String::new()
            };
            result.attributes.insert("city".to_string(), city);
        }

        Ok(result)
    }
}
