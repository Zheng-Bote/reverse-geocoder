//! Configuration parsing and template rendering tests.

use regeocode::ConfigLoader;
use serde_json::json;

const INI: &str = r#"
[strategies]
default = nominatim, google
type = strategies

[config]
quota-file = "state/quota.json"
type = config

[nominatim]
URI = https://example.org/?lat={{ latitude }}&lon={{ longitude }}&l={{ lang }}
API-Key =
Adapter = nominatim
daily-limit = 0
timeout = 60
type = geocoding

[google]
URI = https://example.org/?q={{ latitude }},{{ longitude }}&key={{ apikey }}
API-Key = "secret"
Adapter = "google"
Authorization = Bearer {{ apikey }}
daily-limit = 100
type = geocoding
"#;

#[test]
fn parses_ini_into_configuration() {
    let configuration = ConfigLoader::parse(INI).expect("INI should parse");

    assert_eq!(configuration.quota_file_path, "state/quota.json");
    assert_eq!(configuration.apis.len(), 2);
    assert!(!configuration.apis.contains_key("config"));
    assert!(!configuration.apis.contains_key("strategies"));

    let nominatim = &configuration.apis["nominatim"];
    assert_eq!(nominatim.adapter, "nominatim");
    assert_eq!(nominatim.timeout, 60);
    assert_eq!(nominatim.daily_limit, 0);
    assert_eq!(nominatim.r#type, "geocoding");

    let google = &configuration.apis["google"];
    // Quotes around adapter names are stripped, quotes around API keys are not.
    assert_eq!(google.adapter, "google");
    assert_eq!(google.api_key, "\"secret\"");
    assert_eq!(google.authorization.as_deref(), Some("Bearer {{ apikey }}"));
    // Defaults.
    assert_eq!(google.timeout, 10);
    assert_eq!(google.daily_limit, 100);

    assert!(nominatim.authorization.is_none());
}

#[test]
fn rejects_sections_without_uri_or_api_key() {
    let missing_uri = ConfigLoader::parse("[broken]\nAPI-Key = x\n");
    assert!(missing_uri.is_err());

    let missing_key = ConfigLoader::parse("[broken]\nURI = https://example.org\n");
    assert!(missing_key.is_err());
}

#[test]
fn renders_uri_template() {
    let params = json!({
        "latitude": 48.137,
        "longitude": 11.576,
        "apikey": "key",
        "lang": "de",
        "country_code": "DE",
    });

    let uri = regeocode::config::render_uri(
        "https://example.org/?lat={{ latitude }}&lon={{ longitude }}&key={{ apikey }}&l={{ lang }}&c={{ country_code }}",
        &params,
    )
    .expect("template should render");

    assert_eq!(
        uri,
        "https://example.org/?lat=48.137&lon=11.576&key=key&l=de&c=DE"
    );
}
