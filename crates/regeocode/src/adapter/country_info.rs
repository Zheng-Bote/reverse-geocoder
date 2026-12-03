//! RestCountries (country info) adapter.

use serde_json::Value;

use super::{get_string_safe, get_stringified_safe, Adapter, AddressResult};
use crate::error::{Error, Result};

/// Adapter for the RestCountries API.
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
        }

        Ok(result)
    }
}
