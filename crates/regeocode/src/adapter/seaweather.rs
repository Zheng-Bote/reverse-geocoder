//! Stormglass sea weather adapter.

use serde_json::Value;

use super::{as_i64_lossy, fmt_double, Adapter, AddressResult};
use crate::error::Result;

/// Adapter for the Stormglass sea weather API.
pub struct SeaWeatherAdapter;

impl Adapter for SeaWeatherAdapter {
    fn name(&self) -> &str {
        "seaweather"
    }

    fn parse_response(&self, response_body: &str) -> Result<AddressResult> {
        Ok(parse_sea_weather(response_body))
    }
}

fn get_any_value(current: &Value, key: &str) -> String {
    if let Some(field) = current.get(key).and_then(Value::as_object) {
        if let Some((_, value)) = field.iter().next() {
            if let Some(number) = value.as_f64() {
                return fmt_double(number);
            }
            if let Some(text) = value.as_str() {
                return text.to_string();
            }
        }
    }
    String::new()
}

fn parse_sea_weather(response_body: &str) -> AddressResult {
    let mut result = AddressResult {
        address_english: "Sea Weather Conditions".to_string(),
        address_local: "No data available".to_string(),
        raw_json: response_body.to_string(),
        ..Default::default()
    };

    let outcome: std::result::Result<(), String> = (|| {
        let root: Value = serde_json::from_str(response_body).map_err(|error| error.to_string())?;

        if let Some(meta) = root.get("meta").filter(|value| value.is_object()) {
            if let Some(lat) = meta.get("lat").and_then(Value::as_f64) {
                result
                    .attributes
                    .insert("meta_lat".to_string(), fmt_double(lat));
            }
            if let Some(lng) = meta.get("lng").and_then(Value::as_f64) {
                result
                    .attributes
                    .insert("meta_lng".to_string(), fmt_double(lng));
            }
            if let Some(quota) = meta.get("dailyQuota").and_then(as_i64_lossy) {
                result
                    .attributes
                    .insert("meta_dailyQuota".to_string(), quota.to_string());
            }
            if let Some(count) = meta.get("requestCount").and_then(as_i64_lossy) {
                result
                    .attributes
                    .insert("meta_requestCount".to_string(), count.to_string());
            }
        }

        if let Some(current) = root
            .get("hours")
            .and_then(Value::as_array)
            .and_then(|hours| hours.first())
        {
            let mut summary = String::new();
            let mut first_summary_item = true;

            if let Some(time) = current.get("time").and_then(Value::as_str) {
                result
                    .attributes
                    .insert("time".to_string(), time.to_string());
                summary.push_str(&format!("Time: {time} | "));
            }

            if let Some(fields) = current.as_object() {
                for (key, value) in fields {
                    if key == "time" {
                        continue;
                    }
                    let Some(providers) = value.as_object() else {
                        continue;
                    };
                    for (source, provider_value) in providers {
                        let attribute_key = format!("{key}_{source}");
                        let attribute_value = if let Some(number) = provider_value.as_f64() {
                            fmt_double(number)
                        } else if let Some(text) = provider_value.as_str() {
                            text.to_string()
                        } else {
                            String::new()
                        };

                        result
                            .attributes
                            .insert(attribute_key, attribute_value.clone());

                        if first_summary_item {
                            summary.push_str(&format!("{key}: {attribute_value}"));
                            first_summary_item = false;
                        }
                    }
                }
            }

            let temperature = get_any_value(current, "airTemperature");
            let wave = get_any_value(current, "waveHeight");

            let mut location = String::new();
            if !temperature.is_empty() {
                location.push_str(&format!("Air Temp: {temperature}°C "));
            }
            if !wave.is_empty() {
                location.push_str(&format!("Wave: {wave}m"));
            }

            result.address_local = if location.is_empty() {
                summary
            } else {
                location
            };
        }

        Ok(())
    })();

    if let Err(error) = outcome {
        result.attributes.insert("error".to_string(), error);
    }

    result
}
