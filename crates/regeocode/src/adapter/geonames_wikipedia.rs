//! GeoNames Wikipedia adapter.

use serde_json::Value;

use super::{Adapter, AddressResult};
use crate::error::Result;

/// Adapter for the GeoNames "find nearby Wikipedia" API.
pub struct GeoNamesWikipediaAdapter;

impl Adapter for GeoNamesWikipediaAdapter {
    fn name(&self) -> &str {
        "nearbyWikipedia"
    }

    fn parse_response(&self, response_body: &str) -> Result<AddressResult> {
        let json: Value = match serde_json::from_str(response_body) {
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

        if let Some(first) = json
            .get("geonames")
            .and_then(Value::as_array)
            .and_then(|entries| entries.first())
        {
            if let Some(title) = first.get("title").and_then(Value::as_str) {
                result.address_english = title.to_string();
            }

            if let Some(summary) = first.get("summary").and_then(Value::as_str) {
                result.address_local = summary.to_string();
            }

            if let Some(url) = first.get("wikipediaUrl").and_then(Value::as_str) {
                if result.address_local.is_empty() {
                    result.address_local = url.to_string();
                } else {
                    result.address_local = format!("{} ({})", result.address_local, url);
                }
            }

            if let Some(country_code) = first.get("countryCode").and_then(Value::as_str) {
                result.country_code = country_code.to_string();
            }
        }

        Ok(result)
    }
}
