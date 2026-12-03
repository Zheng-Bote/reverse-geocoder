//! Core behaviour tests using in-memory HTTP and a fake adapter.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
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
        authorization: None,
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
    assert_eq!(json["meta"]["languages"]["default"], "en");
    assert_eq!(json["meta"]["languages"]["local"], "de");
    assert_eq!(json["result"]["address_english"], "EN en");
    assert_eq!(json["result"]["address_local"], "EN de");
    assert_eq!(json["result"]["country_code"], "DE");
    assert_eq!(json["result"]["details"]["marker"], "1");

    assert_eq!(json["result"]["english"]["language"], "en");
    assert_eq!(json["result"]["english"]["address"], "EN en");
    assert_eq!(json["result"]["english"]["country_code"], "DE");
    assert_eq!(json["result"]["english"]["details"]["marker"], "1");
    assert_eq!(json["result"]["local"]["language"], "de");
    assert_eq!(json["result"]["local"]["address"], "EN de");
    assert_eq!(json["result"]["local"]["country_code"], "DE");
    assert_eq!(json["result"]["local"]["details"]["marker"], "1");
}

#[test]
fn derives_local_language_from_country_code() {
    struct ChinaEchoAdapter;

    impl Adapter for ChinaEchoAdapter {
        fn name(&self) -> &str {
            "china"
        }

        fn parse_response(&self, response_body: &str) -> regeocode::Result<AddressResult> {
            Ok(AddressResult {
                address_english: response_body.to_string(),
                address_local: response_body.to_string(),
                country_code: "CN".to_string(),
                ..Default::default()
            })
        }
    }

    let temp = TempDir::new().unwrap();
    let mut config = api_config("china", "http://example.org/ok?lang={{ lang }}");
    config.adapter = "china".to_string();

    let geocoder = ReverseGeocoder::new(
        HashMap::from([("china".to_string(), config)]),
        vec![Box::new(ChinaEchoAdapter)],
        Box::new(RoutingHttpClient),
        temp.path().join("quota.json"),
    );

    let json = geocoder
        .reverse_geocode_json(&Coordinates::new(1.0, 2.0), "china", "")
        .unwrap();

    assert_eq!(json["meta"]["languages"]["local"], "zh-CN");
    assert_eq!(json["result"]["english"]["address"], "en");
    assert_eq!(json["result"]["local"]["language"], "zh-CN");
    assert_eq!(json["result"]["local"]["address"], "zh-CN");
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

struct HeaderCapturingClient {
    seen: Arc<Mutex<Vec<(String, String)>>>,
}

impl HttpClient for HeaderCapturingClient {
    fn get(&self, _url: &str, _timeout: Duration) -> regeocode::Result<HttpResponse> {
        Ok(HttpResponse {
            status_code: 200,
            body: "en".to_string(),
        })
    }

    fn get_with_headers(
        &self,
        url: &str,
        timeout: Duration,
        headers: &[(String, String)],
    ) -> regeocode::Result<HttpResponse> {
        self.seen
            .lock()
            .expect("header lock")
            .extend_from_slice(headers);
        self.get(url, timeout)
    }
}

#[test]
fn sends_authorization_header() {
    let temp = TempDir::new().unwrap();
    let seen = Arc::new(Mutex::new(Vec::new()));

    let mut config = api_config("auth", "http://example.org/ok?lang={{ lang }}");
    config.authorization = Some("Bearer {{ apikey }}".to_string());

    let geocoder = ReverseGeocoder::new(
        HashMap::from([("auth".to_string(), config)]),
        vec![Box::new(EchoAdapter)],
        Box::new(HeaderCapturingClient { seen: seen.clone() }),
        temp.path().join("quota.json"),
    );

    geocoder
        .reverse_geocode(&Coordinates::new(1.0, 2.0), "auth", "en")
        .unwrap();

    let headers = seen.lock().expect("header lock");
    assert!(headers.contains(&("Authorization".to_string(), "Bearer key".to_string())));
}

struct PanickingHttpClient;

impl HttpClient for PanickingHttpClient {
    fn get(&self, _url: &str, _timeout: Duration) -> regeocode::Result<HttpResponse> {
        panic!("country adapters must not perform HTTP requests");
    }
}

fn local_country_geocoder(temp: &TempDir, api_key: &str) -> ReverseGeocoder {
    let mut config = api_config("country", "");
    config.adapter = "country".to_string();
    config.r#type = "info".to_string();
    config.api_key = api_key.to_string();

    ReverseGeocoder::new(
        HashMap::from([("country".to_string(), config)]),
        Vec::<Box<dyn Adapter>>::new(),
        Box::new(PanickingHttpClient),
        temp.path().join("quota.json"),
    )
}

fn country_info_dummy_geocoder(temp: &TempDir) -> ReverseGeocoder {
    let mut config = api_config("country_info", "");
    config.adapter = "country_info".to_string();
    config.r#type = "info".to_string();

    ReverseGeocoder::new(
        HashMap::from([("country_info".to_string(), config)]),
        Vec::<Box<dyn Adapter>>::new(),
        Box::new(PanickingHttpClient),
        temp.path().join("quota.json"),
    )
}

#[test]
fn local_country_uses_bundled_data_without_http() {
    let temp = TempDir::new().unwrap();
    let geocoder = local_country_geocoder(&temp, "DE");

    let result = geocoder
        .reverse_geocode(&Coordinates::new(1.0, 2.0), "country", "en")
        .unwrap();

    assert_eq!(result.address_local, "Germany");
    assert_eq!(result.country_code, "DE");
    assert_eq!(result.attributes["name_common"], "Germany");
    assert_eq!(result.attributes["continents"], "Europe");
    assert_eq!(result.attributes["cca3"], "DEU");
    assert_eq!(result.attributes["capital"], "Berlin");
    assert_eq!(result.attributes["flag_unicode"], "U+1F1E9 U+1F1EA");
}

#[test]
fn local_country_can_use_coordinates_country_code() {
    let temp = TempDir::new().unwrap();
    let geocoder = local_country_geocoder(&temp, "");

    let mut coordinates = Coordinates::new(1.0, 2.0);
    coordinates.country_code = "FR".to_string();
    let result = geocoder
        .reverse_geocode(&coordinates, "country", "en")
        .unwrap();

    assert_eq!(result.address_local, "France");
    assert_eq!(result.country_code, "FR");
}

#[test]
fn local_country_requires_a_country_code() {
    let temp = TempDir::new().unwrap();
    let geocoder = local_country_geocoder(&temp, "");

    let result = geocoder.reverse_geocode(&Coordinates::new(1.0, 2.0), "country", "en");
    assert!(matches!(result, Err(Error::Config(_))));
}

#[test]
fn country_info_dummy_returns_empty_result() {
    let temp = TempDir::new().unwrap();
    let geocoder = country_info_dummy_geocoder(&temp);

    let result = geocoder
        .reverse_geocode(&Coordinates::new(1.0, 2.0), "country_info", "en")
        .unwrap();

    assert!(result.address_english.is_empty());
    assert!(result.address_local.is_empty());
    assert!(result.country_code.is_empty());
    assert!(result.attributes.is_empty());

    let json = geocoder
        .reverse_geocode_json(&Coordinates::new(1.0, 2.0), "country_info", "en")
        .unwrap();
    assert_eq!(json["result"]["title"], "");
    assert_eq!(json["result"]["summary"], "");
    assert_eq!(json["result"]["country_code"], "");
    assert!(json["result"]["data"].as_object().unwrap().is_empty());
}
