//! Google Maps geocoding adapter.

use serde_json::Value;

use super::{get_string_safe, Adapter, AddressResult};
use crate::error::Result;

/// Adapter for the Google Maps Geocoding API.
pub struct GoogleAdapter;

impl Adapter for GoogleAdapter {
    fn name(&self) -> &str {
        "google"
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
            result.address_english = get_string_safe(first, "formatted_address");
            result.address_local = result.address_english.clone();

            if let Some(components) = first.get("address_components").and_then(Value::as_array) {
                for component in components {
                    if !component.is_object() {
                        continue;
                    }
                    let Some(types) = component.get("types").and_then(Value::as_array) else {
                        continue;
                    };
                    let has_type =
                        |wanted: &str| types.iter().any(|value| value.as_str() == Some(wanted));

                    if has_type("country") {
                        result.country_code = get_string_safe(component, "short_name");
                        result.attributes.insert(
                            "country".to_string(),
                            get_string_safe(component, "long_name"),
                        );
                    }
                    if has_type("administrative_area_level_1") {
                        result
                            .attributes
                            .insert("state".to_string(), get_string_safe(component, "long_name"));
                    }
                    if has_type("locality") {
                        result
                            .attributes
                            .insert("city".to_string(), get_string_safe(component, "long_name"));
                    }
                }
            }
        }

        Ok(result)
    }
}
