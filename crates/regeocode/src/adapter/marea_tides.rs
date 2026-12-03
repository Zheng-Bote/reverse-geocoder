//! Marea tides adapter.

use serde_json::Value;

use super::{fmt_double, Adapter, AddressResult};
use crate::error::Result;

/// Adapter for the Marea tides API.
pub struct MareaTidesAdapter;

impl Adapter for MareaTidesAdapter {
    fn name(&self) -> &str {
        "marea_tides"
    }

    fn parse_response(&self, response_body: &str) -> Result<AddressResult> {
        Ok(parse_marea_tides(response_body))
    }
}

fn parse_marea_tides(response_body: &str) -> AddressResult {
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

        if let Some(copyright) = root.get("copyright").and_then(Value::as_str) {
            result
                .attributes
                .insert("copyright".to_string(), copyright.to_string());
        }
        if let Some(source) = root.get("source").and_then(Value::as_str) {
            result
                .attributes
                .insert("source".to_string(), source.to_string());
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
                    format!("{distance:.2} {origin_unit}"),
                );
            }
        }

        if let Some(datums) = root.get("datums").and_then(Value::as_object) {
            for (key, value) in datums {
                if value.is_number() {
                    result.attributes.insert(
                        format!("datum_{key}"),
                        fmt_double(value.as_f64().unwrap_or(0.0)),
                    );
                }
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
            if let Some(height) = current.get("height").and_then(Value::as_f64) {
                result
                    .attributes
                    .insert("current_height".to_string(), fmt_double(height));
            }
            if let Some(state) = current.get("state").and_then(Value::as_str) {
                result
                    .attributes
                    .insert("current_state".to_string(), state.to_string());
            }
        }

        Ok(())
    })();

    if let Err(error) = outcome {
        result.attributes.insert("error".to_string(), error);
    }

    result
}
