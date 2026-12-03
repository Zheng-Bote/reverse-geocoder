//! Provider adapter fixture tests (no network access).

use regeocode::{
    Adapter, BingAdapter, CountryInfoAdapter, GeoNamesTimezoneAdapter, GeoNamesWikipediaAdapter,
    GoogleAdapter, MareaTidesAdapter, NominatimAdapter, OpenCageAdapter, OpenWeatherAdapter,
    PollutionAdapter, SeaWeatherAdapter, TidesAdapter,
};

fn parse(adapter: &dyn Adapter, body: &str) -> regeocode::AddressResult {
    adapter
        .parse_response(body)
        .expect("fixture should parse successfully")
}

#[test]
fn nominatim() {
    let result = parse(
        &NominatimAdapter,
        r#"{
            "display_name": "Marienplatz, München, Deutschland",
            "address": {
                "country_code": "de",
                "country": "Deutschland",
                "state": "Bayern",
                "city": "München"
            }
        }"#,
    );

    assert_eq!(result.address_english, "Marienplatz, München, Deutschland");
    assert_eq!(result.address_local, result.address_english);
    assert_eq!(result.country_code, "de");
    assert_eq!(result.attributes["country"], "Deutschland");
    assert_eq!(result.attributes["state"], "Bayern");
    assert_eq!(result.attributes["city"], "München");
}

#[test]
fn google() {
    let result = parse(
        &GoogleAdapter,
        r#"{
            "results": [{
                "formatted_address": "Marienplatz, 80331 München, Germany",
                "address_components": [
                    {"long_name": "Germany", "short_name": "DE", "types": ["country", "political"]},
                    {"long_name": "Bavaria", "short_name": "BY", "types": ["administrative_area_level_1", "political"]},
                    {"long_name": "Munich", "short_name": "Munich", "types": ["locality", "political"]}
                ]
            }]
        }"#,
    );

    assert_eq!(
        result.address_english,
        "Marienplatz, 80331 München, Germany"
    );
    assert_eq!(result.country_code, "DE");
    assert_eq!(result.attributes["country"], "Germany");
    assert_eq!(result.attributes["state"], "Bavaria");
    assert_eq!(result.attributes["city"], "Munich");
}

#[test]
fn opencage() {
    let result = parse(
        &OpenCageAdapter,
        r#"{
            "results": [{
                "formatted": "Marienplatz, Munich, Germany",
                "components": {
                    "country_code": "de",
                    "continent": "Europe",
                    "country": "Germany",
                    "state": "Bavaria",
                    "town": "Munich"
                }
            }]
        }"#,
    );

    assert_eq!(result.address_english, "Marienplatz, Munich, Germany");
    assert_eq!(result.country_code, "de");
    assert_eq!(result.attributes["continent"], "Europe");
    assert_eq!(result.attributes["city"], "Munich");
}

#[test]
fn bing() {
    let result = parse(
        &BingAdapter,
        r#"{
            "addresses": [{
                "address": {
                    "freeformAddress": "Marienplatz, 80331 München",
                    "countryCode": "DE",
                    "countrySubdivision": "Bavaria",
                    "municipality": "München",
                    "streetNumber": "1"
                }
            }]
        }"#,
    );

    assert_eq!(result.address_english, "Marienplatz, 80331 München");
    assert_eq!(result.country_code, "DE");
    assert_eq!(result.attributes["state"], "Bavaria");
    assert_eq!(result.attributes["city"], "München");
    assert_eq!(result.attributes["streetNumber"], "1");
}

#[test]
fn bing_swallows_invalid_json() {
    let result = parse(&BingAdapter, "not json");
    assert!(result.address_english.is_empty());
    assert_eq!(result.raw_json, "not json");
}

#[test]
fn country_info() {
    let result = parse(
        &CountryInfoAdapter,
        r#"[{
            "name": {"common": "Germany", "official": "Federal Republic of Germany"},
            "cca2": "DE",
            "cca3": "DEU",
            "capital": ["Berlin"],
            "region": "Europe",
            "subregion": "Western Europe",
            "maps": {"openStreetMaps": "https://www.openstreetmap.org/relation/51477"},
            "continents": ["Europe"],
            "currencies": {"EUR": {"name": "Euro", "symbol": "€"}},
            "flags": {"png": "https://flagcdn.com/w320/de.png", "svg": "https://flagcdn.com/de.svg", "alt": "Flag of Germany"}
        }]"#,
    );

    assert_eq!(result.address_english, "Federal Republic of Germany");
    assert_eq!(result.address_local, "Germany");
    assert_eq!(result.country_code, "DE");
    assert_eq!(result.attributes["cca3"], "DEU");
    assert_eq!(result.attributes["capital"], r#"["Berlin"]"#);
    assert_eq!(result.attributes["name_common"], "Germany");
    assert_eq!(
        result.attributes["maps_osm"],
        "https://www.openstreetmap.org/relation/51477"
    );
    assert_eq!(result.attributes["continents"], r#"["Europe"]"#);
}

#[test]
fn country_info_v5() {
    let result = parse(
        &CountryInfoAdapter,
        r#"{"data":{"objects":[{
            "names": {"common": "Germany", "official": "Federal Republic of Germany"},
            "codes": {"alpha_2": "DE", "alpha_3": "DEU"},
            "capitals": [{"name": "Berlin"}],
            "region": "Europe",
            "subregion": "Western Europe",
            "continents": ["Europe"],
            "currencies": [{"code": "EUR", "name": "Euro", "symbol": "€"}],
            "flag": {
                "url_png": "https://flagcdn.com/w320/de.png",
                "url_svg": "https://flagcdn.com/de.svg",
                "emoji": "🇩🇪"
            },
            "links": {"open_street_maps": "https://www.openstreetmap.org/relation/51477"}
        }]}}"#,
    );

    assert_eq!(result.address_english, "Federal Republic of Germany");
    assert_eq!(result.address_local, "Germany");
    assert_eq!(result.country_code, "DE");
    assert_eq!(result.attributes["cca2"], "DE");
    assert_eq!(result.attributes["cca3"], "DEU");
    assert_eq!(result.attributes["capital"], "Berlin");
    assert_eq!(result.attributes["region"], "Europe");
    assert_eq!(result.attributes["subregion"], "Western Europe");
    assert_eq!(result.attributes["name_common"], "Germany");
    assert_eq!(result.attributes["continents"], r#"["Europe"]"#);
    assert!(result.attributes["currencies"].contains("EUR"));
    assert_eq!(
        result.attributes["flag_png"],
        "https://flagcdn.com/w320/de.png"
    );
    assert_eq!(result.attributes["flag_svg"], "https://flagcdn.com/de.svg");
    assert_eq!(result.attributes["flag_alt"], "🇩🇪");
    assert_eq!(
        result.attributes["maps_osm"],
        "https://www.openstreetmap.org/relation/51477"
    );
}

#[test]
fn tides() {
    let result = parse(
        &TidesAdapter,
        r#"{
            "unit": "m",
            "origin": {"distance": 12.5, "unit": "km"},
            "extremes": [
                {"state": "High", "datetime": "2026-01-01T10:00:00Z", "height": 2.345},
                {"state": "Low", "datetime": "2026-01-01T16:00:00Z", "height": 0.5}
            ],
            "heights": [{ "height": 1.2, "state": "rising" }]
        }"#,
    );

    assert_eq!(result.address_english, "Tide Information");
    assert_eq!(result.address_local, "High (2.35m) at 2026-01-01T10:00:00Z");
    assert_eq!(result.attributes["station_distance"], "12.500000 km");
    assert_eq!(result.attributes["event_0_state"], "High");
    assert_eq!(result.attributes["event_0_height"], "2.345000");
    assert_eq!(result.attributes["current_height"], "1.200000");
    assert_eq!(result.attributes["current_state"], "rising");
}

#[test]
fn marea_tides() {
    let result = parse(
        &MareaTidesAdapter,
        r#"{
            "unit": "m",
            "copyright": "Marea",
            "source": "FES2014",
            "origin": {"distance": 3.14159, "unit": "km"},
            "datums": {"LAT": 0.1, "HAT": 3.2},
            "extremes": [
                {"state": "Low", "datetime": "2026-01-01T04:00:00Z", "height": 0.42}
            ],
            "heights": [{ "height": 1.0, "state": "rising" }]
        }"#,
    );

    assert_eq!(result.address_local, "Low (0.42m) at 2026-01-01T04:00:00Z");
    assert_eq!(result.attributes["station_distance"], "3.14 km");
    assert_eq!(result.attributes["datum_LAT"], "0.100000");
    assert_eq!(result.attributes["datum_HAT"], "3.200000");
    assert_eq!(result.attributes["current_height"], "1.000000");
    assert_eq!(result.attributes["current_state"], "rising");
}

#[test]
fn openweather() {
    let result = parse(
        &OpenWeatherAdapter,
        r#"{
            "name": "München",
            "sys": {"country": "DE"},
            "weather": [{"description": "clear sky"}],
            "main": {"temp": 12.5, "feels_like": 11.0, "pressure": 1013, "humidity": 80},
            "wind": {"speed": 3.2, "deg": 180}
        }"#,
    );

    assert_eq!(result.address_english, "München");
    assert_eq!(result.address_local, "clear sky");
    assert_eq!(result.country_code, "DE");
    assert_eq!(result.attributes["condition"], "clear sky");
    assert_eq!(result.attributes["temp"], "12.500000");
    assert_eq!(result.attributes["pressure"], "1013");
    assert_eq!(result.attributes["humidity"], "80");
    assert_eq!(result.attributes["wind_speed"], "3.200000");
    assert_eq!(result.attributes["wind_deg"], "180");
}

#[test]
fn pollution() {
    let result = parse(
        &PollutionAdapter,
        r#"{
            "list": [{
                "main": {"aqi": 2},
                "components": {"co": 201.94, "no2": 0.77}
            }]
        }"#,
    );

    assert_eq!(result.address_english, "Air Quality: Fair");
    assert_eq!(result.attributes["aqi"], "2");
    assert_eq!(result.attributes["co"], "201.940000");
    assert_eq!(result.attributes["no2"], "0.770000");
}

#[test]
fn geonames_timezone() {
    let result = parse(
        &GeoNamesTimezoneAdapter,
        r#"{
            "countryCode": "DE",
            "timezoneId": "Europe/Berlin",
            "time": "2026-12-03 12:00",
            "gmtOffset": 1.0,
            "countryName": "Germany"
        }"#,
    );

    assert_eq!(result.address_english, "Europe/Berlin (Germany)");
    assert_eq!(result.address_local, "2026-12-03 12:00");
    assert_eq!(result.country_code, "DE");
    assert_eq!(result.attributes["timezone_id"], "Europe/Berlin");
    assert_eq!(result.attributes["gmt_offset"], "1");
}

#[test]
fn geonames_wikipedia() {
    let result = parse(
        &GeoNamesWikipediaAdapter,
        r#"{
            "geonames": [{
                "title": "Marienplatz",
                "summary": "A central square in Munich",
                "wikipediaUrl": "de.wikipedia.org/wiki/Marienplatz",
                "countryCode": "DE"
            }]
        }"#,
    );

    assert_eq!(result.address_english, "Marienplatz");
    assert_eq!(
        result.address_local,
        "A central square in Munich (de.wikipedia.org/wiki/Marienplatz)"
    );
    assert_eq!(result.country_code, "DE");
}

#[test]
fn seaweather() {
    let result = parse(
        &SeaWeatherAdapter,
        r#"{
            "meta": {"lat": 48.1, "lng": 11.5, "dailyQuota": 50, "requestCount": 3},
            "hours": [{
                "time": "2026-12-03T12:00:00Z",
                "airTemperature": {"sg": 12.5, "noaa": 11.0},
                "waveHeight": {"sg": 1.2}
            }]
        }"#,
    );

    assert_eq!(result.address_english, "Sea Weather Conditions");
    // Object keys are sorted, so the first provider is `noaa`.
    assert_eq!(
        result.address_local,
        "Air Temp: 11.000000°C Wave: 1.200000m"
    );
    assert_eq!(result.attributes["airTemperature_sg"], "12.500000");
    assert_eq!(result.attributes["airTemperature_noaa"], "11.000000");
    assert_eq!(result.attributes["waveHeight_sg"], "1.200000");
    assert_eq!(result.attributes["meta_lat"], "48.100000");
    assert_eq!(result.attributes["meta_dailyQuota"], "50");
    assert_eq!(result.attributes["time"], "2026-12-03T12:00:00Z");
}

#[test]
fn adapters_report_their_names() {
    assert_eq!(NominatimAdapter.name(), "nominatim");
    assert_eq!(GoogleAdapter.name(), "google");
    assert_eq!(OpenCageAdapter.name(), "opencage");
    assert_eq!(BingAdapter.name(), "bing");
    assert_eq!(CountryInfoAdapter.name(), "country_info");
    assert_eq!(TidesAdapter.name(), "tides");
    assert_eq!(MareaTidesAdapter.name(), "marea_tides");
    assert_eq!(OpenWeatherAdapter.name(), "openweather");
    assert_eq!(PollutionAdapter.name(), "pollution");
    assert_eq!(GeoNamesTimezoneAdapter.name(), "timezone");
    assert_eq!(GeoNamesWikipediaAdapter.name(), "nearbyWikipedia");
    assert_eq!(SeaWeatherAdapter.name(), "seaweather");
}
