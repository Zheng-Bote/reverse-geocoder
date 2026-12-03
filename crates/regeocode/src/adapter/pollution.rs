//! OpenWeather air pollution adapter.

use serde_json::Value;

use super::{as_i64_lossy, fmt_double, Adapter, AddressResult};
use crate::error::Result;

/// Adapter for the OpenWeather air pollution API.
pub struct PollutionAdapter;

impl Adapter for PollutionAdapter {
    fn name(&self) -> &str {
        "pollution"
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
            .get("list")
            .and_then(Value::as_array)
            .and_then(|entries| entries.first())
        {
            if let Some(aqi_value) = first.get("main").and_then(|main| main.get("aqi")) {
                let aqi = as_i64_lossy(aqi_value).unwrap_or(-1);
                result.attributes.insert("aqi".to_string(), aqi.to_string());

                const RATINGS: [&str; 6] = ["", "Good", "Fair", "Moderate", "Poor", "Very Poor"];
                result.address_english = if (1..=5).contains(&aqi) {
                    format!("Air Quality: {}", RATINGS[aqi as usize])
                } else {
                    "Air Quality: Unknown".to_string()
                };
            }

            if let Some(components) = first.get("components").and_then(Value::as_object) {
                for (key, value) in components {
                    if let Some(number) = value.as_f64() {
                        result.attributes.insert(key.clone(), fmt_double(number));
                    }
                }
            }
        }

        Ok(result)
    }
}
