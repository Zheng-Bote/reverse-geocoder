//! Core behaviour tests using in-memory HTTP and a fake adapter.

use std::collections::HashMap;
use std::time::Duration;

use regeocode::adapter::{Adapter, AddressResult};
use regeocode::{
    ApiConfig, Coordinates, Error, HttpClient, HttpResponse, QuotaManager, ReverseGeocoder,
};
use tempfile::TempDir;

struct EchoAdapter;

impl Adapter for EchoAdapter {
    fn name(&self) -> &str {
        "echo"
    }

    fn parse_response(&self, response_body: &str) -> regeocode::Result<AddressResult> {
        let mut result = AddressResult {
            address_english: format!("EN {response_body}"),
            address_local: format!("LOCAL {response_body}"),
            country_code: "DE".to_string(),
            ..Default::default()
        };
        result
            .attributes
            .insert("marker".to_string(), "1".to_string());
        Ok(result)
    }
}

struct RoutingHttpClient;

impl HttpClient for RoutingHttpClient {
    fn get(&self, url: &str, _timeout: Duration) -> regeocode::Result<HttpResponse> {
        if url.contains("fail") {
            return Ok(HttpResponse {
                status_code: 503,
                body: "down".to_string(),
            });
        }

        let language = url.split("lang=").nth(1).unwrap_or("en").to_string();
        Ok(HttpResponse {
            status_code: 200,
            body: language,
        })
    }
}

fn api_config(name: &str, uri_template: &str) -> ApiConfig {
    ApiConfig {
        name: name.to_string(),
        uri_template: uri_template.to_string(),
        api_key: "key".to_string(),
        adapter: "echo".to_string(),
        r#type: "geocoding".to_string(),
        timeout: 1,
        daily_limit: 0,
    }
}

fn build_geocoder(temp: &TempDir, configs: Vec<ApiConfig>) -> ReverseGeocoder {
    let configs = configs
        .into_iter()
        .map(|config| (config.name.clone(), config))
        .collect::<HashMap<_, _>>();

    ReverseGeocoder::new(
        configs,
        vec![Box::new(EchoAdapter)],
        Box::new(RoutingHttpClient),
        temp.path().join("quota.json"),
    )
}

#[test]
fn produces_standard_json_document() {
    let temp = TempDir::new().unwrap();
    let geocoder = build_geocoder(
        &temp,
        vec![api_config("good", "http://example.org/ok?lang={{ lang }}")],
    );

    let json = geocoder
        .reverse_geocode_json(&Coordinates::new(1.0, 2.0), "good", "de")
        .unwrap();

    assert_eq!(json["meta"]["api"], "good");
    assert_eq!(json["meta"]["type"], "geocoding");
    assert_eq!(json["meta"]["latitude"], 1.0);
    assert_eq!(json["meta"]["longitude"], 2.0);
    assert_eq!(json["result"]["address_english"], "EN en");
    assert_eq!(json["result"]["address_local"], "EN de");
    assert_eq!(json["result"]["country_code"], "DE");
    assert_eq!(json["result"]["details"]["marker"], "1");
}

#[test]
fn info_apiset_uses_title_and_data_shape() {
    let temp = TempDir::new().unwrap();
    let mut config = api_config("info", "http://example.org/ok?lang={{ lang }}");
    config.r#type = "info".to_string();
    let geocoder = build_geocoder(&temp, vec![config]);

    let json = geocoder
        .reverse_geocode_json(&Coordinates::new(1.0, 2.0), "info", "")
        .unwrap();

    assert_eq!(json["result"]["title"], "EN en");
    assert_eq!(json["result"]["summary"], "LOCAL en");
    assert!(json["result"].get("data").is_some());
    assert!(json["result"].get("details").is_none());
}

#[test]
fn fallback_uses_next_provider() {
    let temp = TempDir::new().unwrap();
    let geocoder = build_geocoder(
        &temp,
        vec![
            api_config("bad", "http://example.org/fail?lang={{ lang }}"),
            api_config("good", "http://example.org/ok?lang={{ lang }}"),
        ],
    );

    let result = geocoder.reverse_geocode_fallback(
        &Coordinates::new(1.0, 2.0),
        &["bad".to_string(), " good ".to_string()],
        "",
    );

    assert_eq!(result["meta"]["api"], "good");
    assert!(result.get("error").is_none());
}

#[test]
fn fallback_reports_all_failures() {
    let temp = TempDir::new().unwrap();
    let geocoder = build_geocoder(
        &temp,
        vec![api_config("bad", "http://example.org/fail?lang={{ lang }}")],
    );

    let result =
        geocoder.reverse_geocode_fallback(&Coordinates::new(1.0, 2.0), &["bad".to_string()], "");

    assert_eq!(result["error"], "All providers failed");
    assert_eq!(result["last_attempt"]["provider"], "bad");
    assert_eq!(result["last_attempt"]["error"], "Provider failed");
}

#[test]
fn enforces_daily_quota() {
    let temp = TempDir::new().unwrap();
    let mut config = api_config("limited", "http://example.org/ok?lang={{ lang }}");
    config.daily_limit = 1;
    let geocoder = build_geocoder(&temp, vec![config]);

    geocoder
        .reverse_geocode(&Coordinates::new(1.0, 2.0), "limited", "en")
        .unwrap();

    let second = geocoder.reverse_geocode(&Coordinates::new(1.0, 2.0), "limited", "en");
    assert!(matches!(second, Err(Error::QuotaExceeded(name)) if name == "limited"));
}

#[test]
fn reports_unknown_api() {
    let temp = TempDir::new().unwrap();
    let geocoder = build_geocoder(
        &temp,
        vec![api_config("good", "http://example.org/ok?lang={{ lang }}")],
    );

    let result = geocoder.reverse_geocode(&Coordinates::new(1.0, 2.0), "missing", "en");
    assert!(matches!(result, Err(Error::UnknownApi(name)) if name == "missing"));
}

#[test]
fn batch_preserves_input_order() {
    let temp = TempDir::new().unwrap();
    let geocoder = build_geocoder(
        &temp,
        vec![api_config("good", "http://example.org/ok?lang={{ lang }}")],
    );

    let inputs = vec![
        Coordinates::new(1.0, 1.0),
        Coordinates::new(2.0, 2.0),
        Coordinates::new(3.0, 3.0),
    ];
    let results = geocoder.batch_reverse_geocode(&inputs, &["good".to_string()], "de");

    assert_eq!(results.len(), 3);
    for (index, result) in results.iter().enumerate() {
        assert_eq!(result["meta"]["latitude"], inputs[index].latitude);
    }
}

#[test]
fn quota_manager_persists_and_resets_counts() {
    let temp = TempDir::new().unwrap();
    let path = temp.path().join("quota.json");

    {
        let quota = QuotaManager::new(&path);
        assert!(quota.try_consume("api", 2));
        assert!(quota.try_consume("api", 2));
        assert!(!quota.try_consume("api", 2));
    }

    let quota = QuotaManager::new(&path);
    assert!(!quota.try_consume("api", 2));
    assert!(quota.try_consume("other", 1));
    assert!(quota.file_path().exists());
}

#[test]
fn unlimited_quota_does_not_touch_state_file() {
    let temp = TempDir::new().unwrap();
    let path = temp.path().join("quota.json");
    let quota = QuotaManager::new(&path);

    assert!(quota.try_consume("api", 0));
    assert!(!path.exists());
}
