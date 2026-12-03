//! OpenWeather current weather adapter.

use serde_json::Value;

use super::{as_i64_lossy, fmt_double, Adapter, AddressResult};
use crate::error::Result;

/// Adapter for the OpenWeather current weather API.
pub struct OpenWeatherAdapter;

impl Adapter for OpenWeatherAdapter {
    fn name(&self) -> &str {
        "openweather"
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

        if let Some(name) = json.get("name").and_then(Value::as_str) {
            result.address_english = name.to_string();
        }

        if let Some(country) = json
            .get("sys")
            .and_then(|sys| sys.get("country"))
            .and_then(Value::as_str)
        {
            result.country_code = country.to_string();
        }

        if let Some(first) = json
            .get("weather")
            .and_then(Value::as_array)
            .and_then(|entries| entries.first())
        {
            if let Some(description) = first.get("description").and_then(Value::as_str) {
                result.address_local = description.to_string();
                result
                    .attributes
                    .insert("condition".to_string(), description.to_string());
            }
        }

        if let Some(main) = json.get("main").filter(|value| value.is_object()) {
            for key in ["temp", "feels_like"] {
                let value = main.get(key).and_then(Value::as_f64).unwrap_or(0.0);
                result.attributes.insert(key.to_string(), fmt_double(value));
            }
            for key in ["pressure", "humidity"] {
                let value = main.get(key).and_then(as_i64_lossy).unwrap_or(0);
                result.attributes.insert(key.to_string(), value.to_string());
            }
        }

        if let Some(wind) = json.get("wind").filter(|value| value.is_object()) {
            let speed = wind.get("speed").and_then(Value::as_f64).unwrap_or(0.0);
            let degrees = wind.get("deg").and_then(as_i64_lossy).unwrap_or(0);
            result
                .attributes
                .insert("wind_speed".to_string(), fmt_double(speed));
            result
                .attributes
                .insert("wind_deg".to_string(), degrees.to_string());
        }

        Ok(result)
    }
}
