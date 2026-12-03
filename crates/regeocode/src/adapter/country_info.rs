//! RestCountries country info adapter.
//!
//! Supports both the legacy v3.1 array response and the v5
//! `{ "data": { "objects": [ ... ] } }` response.

use serde_json::Value;

use super::{get_string_safe, get_stringified_safe, Adapter, AddressResult};
use crate::error::{Error, Result};

/// Adapter for the RestCountries API (v3.1 and v5 shapes).
pub struct CountryInfoAdapter;

impl Adapter for CountryInfoAdapter {
    fn name(&self) -> &str {
        "country_info"
    }

    fn parse_response(&self, response_body: &str) -> Result<AddressResult> {
        let full_json: Value = serde_json::from_str(response_body)?;

        let mut result = AddressResult {
            raw_json: response_body.to_string(),
            ..Default::default()
        };

        if let Some(country) = full_json.as_array().and_then(|countries| countries.first()) {
            map_v3_1(country, &mut result)?;
        } else if let Some(country) = full_json
            .get("data")
            .and_then(|data| data.get("objects"))
            .and_then(Value::as_array)
            .and_then(|objects| objects.first())
        {
            map_v5(country, &mut result);
        }

        Ok(result)
    }
}

fn map_v3_1(country: &Value, result: &mut AddressResult) -> Result<()> {
    let name = country
        .get("name")
        .ok_or_else(|| Error::Parse("missing 'name' field".to_string()))?;

    result.country_code = get_string_safe(country, "cca2");
    result.address_english = get_stringified_safe(name, "official");
    result.address_local = get_stringified_safe(name, "common");

    result
        .attributes
        .insert("cca2".to_string(), result.country_code.clone());
    result
        .attributes
        .insert("cca3".to_string(), get_string_safe(country, "cca3"));
    result.attributes.insert(
        "capital".to_string(),
        get_stringified_safe(country, "capital"),
    );
    result
        .attributes
        .insert("region".to_string(), get_string_safe(country, "region"));
    result.attributes.insert(
        "subregion".to_string(),
        get_string_safe(country, "subregion"),
    );

    if let Some(maps) = country.get("maps").filter(|value| value.is_object()) {
        result.attributes.insert(
            "maps_osm".to_string(),
            get_string_safe(maps, "openStreetMaps"),
        );
    }

    result.attributes.insert(
        "continents".to_string(),
        get_stringified_safe(country, "continents"),
    );

    if let Some(name) = country.get("name").filter(|value| value.is_object()) {
        result.attributes.insert(
            "name_official".to_string(),
            get_string_safe(name, "official"),
        );
        result
            .attributes
            .insert("name_common".to_string(), get_string_safe(name, "common"));
    }

    result.attributes.insert(
        "currencies".to_string(),
        get_stringified_safe(country, "currencies"),
    );

    if let Some(flags) = country.get("flags").filter(|value| value.is_object()) {
        result
            .attributes
            .insert("flag_png".to_string(), get_string_safe(flags, "png"));
        result
            .attributes
            .insert("flag_svg".to_string(), get_string_safe(flags, "svg"));
        result
            .attributes
            .insert("flag_alt".to_string(), get_string_safe(flags, "alt"));
    }

    Ok(())
}

fn map_v5(country: &Value, result: &mut AddressResult) {
    let names = country.get("names");
    let codes = country.get("codes");

    let name_common = names
        .and_then(|names| names.get("common"))
        .and_then(Value::as_str)
        .unwrap_or("");
    let name_official = names
        .and_then(|names| names.get("official"))
        .and_then(Value::as_str)
        .unwrap_or(name_common);

    result.address_english = name_official.to_string();
    result.address_local = name_common.to_string();

    let cca2 = codes
        .and_then(|codes| codes.get("alpha_2"))
        .and_then(Value::as_str)
        .unwrap_or("");
    result.country_code = cca2.to_string();

    result
        .attributes
        .insert("cca2".to_string(), cca2.to_string());
    result.attributes.insert(
        "cca3".to_string(),
        codes
            .and_then(|codes| codes.get("alpha_3"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
    );
    result
        .attributes
        .insert("capital".to_string(), extract_v5_capital(country));
    result
        .attributes
        .insert("region".to_string(), get_string_safe(country, "region"));
    result.attributes.insert(
        "subregion".to_string(),
        get_string_safe(country, "subregion"),
    );

    let maps_osm = country
        .get("links")
        .and_then(|links| links.get("open_street_maps"))
        .and_then(Value::as_str)
        .or_else(|| {
            country
                .get("maps")
                .and_then(|maps| maps.get("openStreetMaps"))
                .and_then(Value::as_str)
        })
        .unwrap_or("");
    result
        .attributes
        .insert("maps_osm".to_string(), maps_osm.to_string());

    result.attributes.insert(
        "continents".to_string(),
        get_stringified_safe(country, "continents"),
    );
    result
        .attributes
        .insert("name_official".to_string(), name_official.to_string());
    result
        .attributes
        .insert("name_common".to_string(), name_common.to_string());
    result.attributes.insert(
        "currencies".to_string(),
        get_stringified_safe(country, "currencies"),
    );

    if let Some(flag) = country.get("flag").filter(|value| value.is_object()) {
        let png = flag
            .get("url_png")
            .and_then(Value::as_str)
            .or_else(|| flag.get("png").and_then(Value::as_str))
            .unwrap_or("");
        let svg = flag
            .get("url_svg")
            .and_then(Value::as_str)
            .or_else(|| flag.get("svg").and_then(Value::as_str))
            .unwrap_or("");
        let alt = flag
            .get("alt")
            .and_then(Value::as_str)
            .or_else(|| flag.get("emoji").and_then(Value::as_str))
            .unwrap_or("");

        result
            .attributes
            .insert("flag_png".to_string(), png.to_string());
        result
            .attributes
            .insert("flag_svg".to_string(), svg.to_string());
        result
            .attributes
            .insert("flag_alt".to_string(), alt.to_string());
    }
}

fn extract_v5_capital(country: &Value) -> String {
    country
        .get("capitals")
        .and_then(Value::as_array)
        .and_then(|capitals| capitals.first())
        .map(|capital| {
            capital
                .get("name")
                .and_then(Value::as_str)
                .or_else(|| capital.as_str())
                .unwrap_or("")
                .to_string()
        })
        .unwrap_or_default()
}
