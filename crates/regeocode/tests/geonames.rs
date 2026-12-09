//! GeoNames continent and local-language lookups (issue #1, AC-1 … AC-4).

use std::collections::HashMap;
use std::time::Duration;

use regeocode::adapter::{Adapter, AddressResult};
use regeocode::{geonames, ApiConfig, Coordinates, HttpClient, HttpResponse, ReverseGeocoder};
use tempfile::TempDir;

/// Adapter that reports a fixed country code, like a geocoding provider.
struct CountryCodeAdapter {
    country_code: String,
}

impl Adapter for CountryCodeAdapter {
    fn name(&self) -> &str {
        "echo"
    }

    fn parse_response(&self, response_body: &str) -> regeocode::Result<AddressResult> {
        Ok(AddressResult {
            address_english: response_body.to_string(),
            address_local: response_body.to_string(),
            country_code: self.country_code.clone(),
            ..Default::default()
        })
    }
}

/// HTTP client that echoes the requested language, like a provider that
/// answers in the requested language.
struct LanguageEchoClient;

impl HttpClient for LanguageEchoClient {
    fn get(&self, url: &str, _timeout: Duration) -> regeocode::Result<HttpResponse> {
        let language = url.split("lang=").nth(1).unwrap_or("en").to_string();
        Ok(HttpResponse {
            status_code: 200,
            body: language,
        })
    }
}

/// Builds a geocoder whose geocoding provider always reports `country_code`.
fn geocoder_for_country(temp: &TempDir, country_code: &str) -> ReverseGeocoder {
    let config = ApiConfig {
        name: "echo".to_string(),
        uri_template: "http://example.org/ok?lang={{ lang }}".to_string(),
        api_key: "key".to_string(),
        adapter: "echo".to_string(),
        r#type: "geocoding".to_string(),
        timeout: 1,
        daily_limit: 0,
        authorization: None,
    };

    ReverseGeocoder::new(
        HashMap::from([("echo".to_string(), config)]),
        vec![Box::new(CountryCodeAdapter {
            country_code: country_code.to_string(),
        })],
        Box::new(LanguageEchoClient),
        temp.path().join("quota.json"),
    )
}

/// AC-1: continent for one country of every continent code.
#[test]
fn ac1_continent_matches_geonames_mapping() {
    assert_eq!(geonames::continent_for_country("NG"), Some("Africa"));
    assert_eq!(geonames::continent_for_country("AQ"), Some("Antarctica"));
    assert_eq!(geonames::continent_for_country("CN"), Some("Asia"));
    assert_eq!(geonames::continent_for_country("DE"), Some("Europe"));
    assert_eq!(geonames::continent_for_country("US"), Some("North America"));
    assert_eq!(geonames::continent_for_country("AU"), Some("Oceania"));
    assert_eq!(geonames::continent_for_country("BR"), Some("South America"));

    // Codes are matched case-insensitively; unknown codes have no continent.
    assert_eq!(geonames::continent_for_country("ng"), Some("Africa"));
    assert_eq!(geonames::continent_for_country("XX"), None);
}

/// AC-2: local language from the GeoNames table — first language, primary
/// subtag only; Chinese keeps its region.
#[test]
fn ac2_local_language_from_geonames() {
    assert_eq!(geonames::language_for_country("DE"), Some("de"));
    assert_eq!(geonames::language_for_country("CH"), Some("de"));
    assert_eq!(geonames::language_for_country("BE"), Some("nl"));
    assert_eq!(geonames::language_for_country("PL"), Some("pl"));
    assert_eq!(geonames::language_for_country("BR"), Some("pt"));
    assert_eq!(geonames::language_for_country("CN"), Some("zh-CN"));
    assert_eq!(geonames::language_for_country("TW"), Some("zh-TW"));

    // End-to-end: the dual-language lookup derives the local language from
    // the provider's country code (BE was "en" before the GeoNames table).
    let temp = TempDir::new().unwrap();
    let geocoder = geocoder_for_country(&temp, "BE");
    let json = geocoder
        .reverse_geocode_json(&Coordinates::new(50.85, 4.35), "echo", "")
        .unwrap();
    assert_eq!(json["meta"]["languages"]["local"], "nl");
}

/// AC-3: countries without GeoNames language data (AQ) and unknown codes
/// fall back to the legacy table, else English.
#[test]
fn ac3_missing_language_falls_back_to_english() {
    // The GeoNames table lists no language for AQ and does not know XX.
    assert_eq!(geonames::language_for_country("AQ"), None);
    assert_eq!(geonames::language_for_country("XX"), None);

    // Neither code is in the legacy table either, so both end up as English.
    for country_code in ["AQ", "XX"] {
        let temp = TempDir::new().unwrap();
        let geocoder = geocoder_for_country(&temp, country_code);
        let json = geocoder
            .reverse_geocode_json(&Coordinates::new(1.0, 2.0), "echo", "")
            .unwrap();
        assert_eq!(json["meta"]["languages"]["local"], "en");
    }
}

/// AC-4: Europe stays Europe. The existing round-trip tests in
/// `crates/reverse-geo-batch/tests/metadata.rs` write "Europe" for Germany;
/// the GeoNames path must produce the same value as the countries.json
/// region, so those tests keep passing.
#[test]
fn ac4_europe_stays_europe() {
    let countries = regeocode::CountryAdapter::embedded().expect("embedded country data");
    assert_eq!(countries.get_country("DE")["region"], "Europe");
    assert_eq!(geonames::continent_for_country("DE"), Some("Europe"));
}
