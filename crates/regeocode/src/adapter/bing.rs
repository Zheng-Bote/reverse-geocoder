//! Azure Maps / Bing reverse geocoding adapter.

use serde_json::Value;

use super::{fmt_double, Adapter, AddressResult};
use crate::error::Result;

/// Adapter for the Azure Maps (Bing) reverse geocoding API.
pub struct BingAdapter;

impl Adapter for BingAdapter {
    fn name(&self) -> &str {
        "bing"
    }

    fn parse_response(&self, response_body: &str) -> Result<AddressResult> {
        // The original implementation swallows parse errors and returns an
        // empty result, so we do the same.
        let root: Value = match serde_json::from_str(response_body) {
            Ok(value) => value,
            Err(_) => {
                return Ok(AddressResult {
                    raw_json: response_body.to_string(),
                    ..Default::default()
                })
            }
        };

        let mut result = AddressResult {
            raw_json: response_body.to_string(),
            ..Default::default()
        };

        if let Some(first_hit) = root
            .get("addresses")
            .and_then(Value::as_array)
            .and_then(|addresses| addresses.first())
        {
            if let Some(address) = first_hit.get("address").filter(|value| value.is_object()) {
                if let Some(freeform) = address.get("freeformAddress").and_then(Value::as_str) {
                    result.address_english = freeform.to_string();
                    result.address_local = freeform.to_string();
                }

                if let Some(country_code) = address.get("countryCode").and_then(Value::as_str) {
                    result.country_code = country_code.to_string();
                }

                if let Some(fields) = address.as_object() {
                    for (key, value) in fields {
                        if let Some(text) = value.as_str() {
                            result.attributes.insert(key.clone(), text.to_string());
                            if key == "countrySubdivision" {
                                result
                                    .attributes
                                    .insert("state".to_string(), text.to_string());
                            }
                            if key == "municipality" {
                                result
                                    .attributes
                                    .insert("city".to_string(), text.to_string());
                            }
                        } else if value.is_number() {
                            let text = match value.as_i64() {
                                Some(integer) => integer.to_string(),
                                None => fmt_double(value.as_f64().unwrap_or(0.0)),
                            };
                            result.attributes.insert(key.clone(), text);
                        } else if let Some(boolean) = value.as_bool() {
                            result.attributes.insert(
                                key.clone(),
                                if boolean { "true" } else { "false" }.to_string(),
                            );
                        }
                    }
                }
            }

            if let Some(position) = first_hit.get("position") {
                match position.as_str() {
                    Some(text) => {
                        result
                            .attributes
                            .insert("position_raw".to_string(), text.to_string());
                    }
                    // `get<std::string>()` would throw in C++ and abort the
                    // remaining parsing; mirror that by returning early.
                    None => return Ok(result),
                }
            }
        }

        Ok(result)
    }
}
