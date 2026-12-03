//! Tests for the local country data adapter.

use regeocode::CountryAdapter;

#[test]
fn embedded_data_contains_expected_countries() {
    let adapter = CountryAdapter::embedded().expect("embedded country data should parse");

    let china = adapter.get_country("cn");
    assert_eq!(china["name.common"], "China");
    assert_eq!(china["name.official"], "People's Republic of China");
    assert_eq!(china["cca2"], "CN");
    assert_eq!(china["cca3"], "CHN");
    assert_eq!(china["capital"], "Beijing");
    assert_eq!(china["region"], "Asia");
    assert_eq!(china["flag"], "🇨🇳");
    assert_eq!(china["flag_unicode"], "U+1F1E8 U+1F1F3");
    assert_eq!(
        china["flag_url"],
        "https://github.com/lipis/flag-icons/blob/main/flags/4x3/cn.svg"
    );

    let germany = adapter.get_country("DE");
    assert_eq!(germany["name.common"], "Germany");
    assert_eq!(germany["capital"], "Berlin");
    assert_eq!(germany["flag_unicode"], "U+1F1E9 U+1F1EA");
    assert_eq!(
        germany["flag_url"],
        "https://github.com/lipis/flag-icons/blob/main/flags/4x3/de.svg"
    );
}

#[test]
fn unknown_country_returns_empty_object() {
    let adapter = CountryAdapter::embedded().unwrap();
    let unknown = adapter.get_country("XX");

    assert!(unknown.is_object());
    assert!(unknown.as_object().unwrap().is_empty());
}

#[test]
fn rejects_non_array_data() {
    let error = CountryAdapter::from_json_str(r#"{"not": "an array"}"#);
    assert!(error.is_err());
}
