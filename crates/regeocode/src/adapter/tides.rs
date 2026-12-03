//! Tides adapter.

use serde_json::Value;

use super::{fmt_double, Adapter, AddressResult};
use crate::error::Result;

/// Adapter for the tides API.
pub struct TidesAdapter;

impl Adapter for TidesAdapter {
    fn name(&self) -> &str {
        "tides"
    }

    fn parse_response(&self, response_body: &str) -> Result<AddressResult> {
        Ok(parse_tides(response_body))
    }
}

fn parse_tides(response_body: &str) -> AddressResult {
    let mut result = AddressResult {
        address_english: "Tide Information".to_string(),
        address_local: "No data available".to_string(),
        raw_json: response_body.to_string(),
        ..Default::default()
    };

    let outcome: std::result::Result<(), String> = (|| {
        let root: Value = serde_json::from_str(response_body).map_err(|error| error.to_string())?;

        let unit = root
            .get("unit")
            .and_then(Value::as_str)
            .unwrap_or("m")
            .to_string();
        result.attributes.insert("unit".to_string(), unit.clone());

        if let Some(disclaimer) = root.get("disclaimer").and_then(Value::as_str) {
            result
                .attributes
                .insert("disclaimer".to_string(), disclaimer.to_string());
        }

        if let Some(origin) = root.get("origin").filter(|value| value.is_object()) {
            if origin.get("distance").is_some() && origin.get("unit").is_some() {
                let distance = origin
                    .get("distance")
                    .and_then(Value::as_f64)
                    .unwrap_or(0.0);
                let origin_unit = origin.get("unit").and_then(Value::as_str).unwrap_or("");
                result.attributes.insert(
                    "station_distance".to_string(),
                    format!("{} {}", fmt_double(distance), origin_unit),
                );
            }
        }

        if let Some(extremes) = root.get("extremes").and_then(Value::as_array) {
            if !extremes.is_empty() {
                let mut summary = String::new();
                for (index, item) in extremes.iter().take(5).enumerate() {
                    let state = item
                        .get("state")
                        .and_then(Value::as_str)
                        .ok_or("missing state")?;
                    let time = item
                        .get("datetime")
                        .and_then(Value::as_str)
                        .ok_or("missing datetime")?;
                    let height = item
                        .get("height")
                        .and_then(Value::as_f64)
                        .ok_or("missing height")?;

                    let prefix = format!("event_{index}");
                    result
                        .attributes
                        .insert(format!("{prefix}_state"), state.to_string());
                    result
                        .attributes
                        .insert(format!("{prefix}_time"), time.to_string());
                    result
                        .attributes
                        .insert(format!("{prefix}_height"), fmt_double(height));

                    if index == 0 {
                        summary = format!("{state} ({height:.2}{unit}) at {time}");
                    }
                }
                result.address_local = summary;
            }
        }

        if let Some(current) = root
            .get("heights")
            .and_then(Value::as_array)
            .and_then(|heights| heights.first())
        {
            let height = current
                .get("height")
                .and_then(Value::as_f64)
                .ok_or("missing height")?;
            let state = current
                .get("state")
                .and_then(Value::as_str)
                .ok_or("missing state")?;
            result
                .attributes
                .insert("current_height".to_string(), fmt_double(height));
            result
                .attributes
                .insert("current_state".to_string(), state.to_string());
        }

        Ok(())
    })();

    if let Err(error) = outcome {
        result.attributes.insert("error".to_string(), error);
    }

    result
}
