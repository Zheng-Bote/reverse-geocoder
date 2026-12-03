//! OpenCage geocoding adapter.

use serde_json::Value;

use super::{get_string_safe, Adapter, AddressResult};
use crate::error::Result;

/// Adapter for the OpenCage Data Geocoding API.
pub struct OpenCageAdapter;

impl Adapter for OpenCageAdapter {
    fn name(&self) -> &str {
        "opencage"
    }

    fn parse_response(&self, response_body: &str) -> Result<AddressResult> {
        let json: Value = serde_json::from_str(response_body)?;

        let mut result = AddressResult {
            raw_json: response_body.to_string(),
            ..Default::default()
        };

        if let Some(first) = json
            .get("results")
            .and_then(Value::as_array)
            .and_then(|results| results.first())
        {
            result.address_english = get_string_safe(first, "formatted");
            result.address_local = result.address_english.clone();

            if let Some(components) = first.get("components").filter(|value| value.is_object()) {
                result.country_code = get_string_safe(components, "country_code");
                result.attributes.insert(
                    "continent".to_string(),
                    get_string_safe(components, "continent"),
                );
                result.attributes.insert(
                    "country".to_string(),
                    get_string_safe(components, "country"),
                );
                result
                    .attributes
                    .insert("state".to_string(), get_string_safe(components, "state"));

                let city = if components.get("city").is_some() {
                    get_string_safe(components, "city")
                } else if components.get("town").is_some() {
                    get_string_safe(components, "town")
                } else if components.get("village").is_some() {
                    get_string_safe(components, "village")
                } else {
                    String::new()
                };
                result.attributes.insert("city".to_string(), city);
            }
        }

        Ok(result)
    }
}
