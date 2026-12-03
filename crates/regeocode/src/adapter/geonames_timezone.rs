//! GeoNames timezone adapter.

use serde_json::Value;

use super::{Adapter, AddressResult};
use crate::error::Result;

/// Adapter for the GeoNames timezone API.
pub struct GeoNamesTimezoneAdapter;

impl Adapter for GeoNamesTimezoneAdapter {
    fn name(&self) -> &str {
        "timezone"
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

        // GeoNames returns a `status` object on errors.
        if json.get("status").is_some() {
            return Ok(result);
        }

        if let Some(country_code) = json.get("countryCode").and_then(Value::as_str) {
            result.country_code = country_code.to_string();
        }

        if let Some(timezone) = json.get("timezoneId").and_then(Value::as_str) {
            result.address_english = timezone.to_string();
            result
                .attributes
                .insert("timezone_id".to_string(), timezone.to_string());
        }

        if let Some(time) = json.get("time").and_then(Value::as_str) {
            result.address_local = time.to_string();
            result
                .attributes
                .insert("local_time".to_string(), time.to_string());
        }

        if let Some(offset) = json.get("gmtOffset").and_then(Value::as_f64) {
            result
                .attributes
                .insert("gmt_offset".to_string(), format!("{offset}"));
        }

        if let Some(country_name) = json.get("countryName").and_then(Value::as_str) {
            if result.address_english.is_empty() {
                result.address_english = country_name.to_string();
            } else {
                result.address_english = format!("{} ({})", result.address_english, country_name);
            }
        }

        Ok(result)
    }
}
