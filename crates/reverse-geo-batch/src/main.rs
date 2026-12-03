//! Photo geotagging CLI (port of the C++ `reverse_geo_batch` tool).

use std::fs;
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Mutex;

use clap::Parser;
use lru::LruCache;
use rayon::prelude::*;
use regeocode::{
    Adapter, BingAdapter, ConfigLoader, Configuration, Coordinates, CountryAdapter,
    CountryInfoAdapter, GeoNamesTimezoneAdapter, GeoNamesWikipediaAdapter, GoogleAdapter,
    MareaTidesAdapter, NominatimAdapter, OpenCageAdapter, OpenWeatherAdapter, PollutionAdapter,
    ReqwestHttpClient, ReverseGeocoder, SeaWeatherAdapter, TidesAdapter,
};
use reverse_geo_batch::geo::{collect_images, get_image_timestamp, parse_exif_gps_to_decimal};
use reverse_geo_batch::gexiv2::{self, Metadata};
use serde::Serialize;
use serde_json::Value;

#[derive(Parser, Debug)]
#[command(
    name = "reverse-geo-batch",
    version,
    about = "Reverse Geocoding CLI (photo geotagging)"
)]
struct Cli {
    /// Latitude
    #[arg(long, default_value_t = 0.0)]
    lat: f64,

    /// Longitude
    #[arg(long, default_value_t = 0.0)]
    lon: f64,

    /// Config file
    #[arg(long, default_value = "re-geocode.ini")]
    config: PathBuf,

    /// Comma-separated list of APIs (priority list)
    #[arg(long, default_value = "opencage,nominatim,google,bing")]
    strategy: String,

    /// API name (overrides strategy)
    #[arg(long, default_value = "")]
    api: String,

    /// Language
    #[arg(long, default_value = "")]
    lang: String,

    /// Run a demo batch process
    #[arg(long)]
    batch: bool,

    /// Folder to scan for images
    #[arg(long)]
    folder: Option<PathBuf>,

    /// Scan folder recursively
    #[arg(long = "rekursive")]
    recursive: bool,

    /// Rename files by timestamp
    #[arg(long)]
    rename: bool,

    /// Copyright text to write into metadata
    #[arg(long, default_value = "")]
    copyright: String,
}

struct GeoCache {
    inner: Mutex<LruCache<String, Value>>,
}

impl GeoCache {
    fn new(capacity: usize) -> Self {
        let capacity = NonZeroUsize::new(capacity.max(1)).expect("capacity is non-zero");
        Self {
            inner: Mutex::new(LruCache::new(capacity)),
        }
    }

    fn get(&self, key: &str) -> Option<Value> {
        let mut cache = self.inner.lock().ok()?;
        cache.get(key).cloned()
    }

    fn put(&self, key: String, value: Value) {
        if let Ok(mut cache) = self.inner.lock() {
            cache.put(key, value);
        }
    }
}

struct Settings {
    geocoder: ReverseGeocoder,
    country: CountryAdapter,
    priority_list: Vec<String>,
    lang: String,
    copyright: Option<String>,
    rename: bool,
    cache: GeoCache,
}

impl Settings {
    fn cached_geocode(&self, coordinates: &Coordinates, priority_list: &[String]) -> Value {
        let key = format!(
            "{:.6},{:.6}|{}|{}",
            coordinates.latitude,
            coordinates.longitude,
            priority_list.first().map(String::as_str).unwrap_or(""),
            self.lang
        );

        if let Some(value) = self.cache.get(&key) {
            return value;
        }

        let value = self
            .geocoder
            .reverse_geocode_fallback(coordinates, priority_list, &self.lang);
        self.cache.put(key, value.clone());
        value
    }
}

fn parse_list(input: &str) -> Vec<String> {
    input
        .split(',')
        .map(|segment| segment.trim_matches(' '))
        .filter(|segment| !segment.is_empty())
        .map(str::to_string)
        .collect()
}

fn dump_pretty(value: &Value) -> String {
    let mut buffer = Vec::new();
    let formatter = serde_json::ser::PrettyFormatter::with_indent(b"    ");
    let mut serializer = serde_json::Serializer::with_formatter(&mut buffer, formatter);
    value
        .serialize(&mut serializer)
        .expect("serializing JSON value cannot fail");
    String::from_utf8(buffer).expect("JSON output is valid UTF-8")
}

fn all_adapters() -> Vec<Box<dyn Adapter>> {
    vec![
        Box::new(NominatimAdapter),
        Box::new(GoogleAdapter),
        Box::new(OpenCageAdapter),
        Box::new(BingAdapter),
        Box::new(CountryInfoAdapter),
        Box::new(GeoNamesTimezoneAdapter),
        Box::new(GeoNamesWikipediaAdapter),
        Box::new(OpenWeatherAdapter),
        Box::new(PollutionAdapter),
        Box::new(MareaTidesAdapter),
        Box::new(TidesAdapter),
        Box::new(SeaWeatherAdapter),
    ]
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Fatal Error: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run(cli: Cli) -> Result<(), Box<dyn std::error::Error>> {
    if let Err(error) = gexiv2::initialize() {
        eprintln!("gexiv2 init error: {error}");
    }

    let configuration = ConfigLoader::new(&cli.config).load()?;
    let Configuration {
        apis,
        quota_file_path,
    } = configuration;

    let geocoder = ReverseGeocoder::new(
        apis,
        all_adapters(),
        Box::new(ReqwestHttpClient::new()),
        quota_file_path,
    );

    let priority_list = if cli.api.is_empty() {
        parse_list(&cli.strategy)
    } else {
        vec![cli.api.clone()]
    };

    let settings = Settings {
        geocoder,
        country: CountryAdapter::embedded()?,
        priority_list,
        lang: cli.lang.clone(),
        copyright: if cli.copyright.is_empty() {
            None
        } else {
            Some(cli.copyright.clone())
        },
        rename: cli.rename,
        cache: GeoCache::new(1024),
    };

    if let Some(folder) = &cli.folder {
        process_folder(folder, cli.recursive, &settings);
        return Ok(());
    }

    if cli.batch {
        println!("Starting DEMO Batch Processing...");
        let inputs = vec![
            Coordinates::new(48.1351, 11.5820),  // Munich
            Coordinates::new(52.5200, 13.4050),  // Berlin
            Coordinates::new(48.8566, 2.3522),   // Paris
            Coordinates::new(48.2082, 16.3738),  // Vienna
            Coordinates::new(40.7128, -74.0060), // New York
        ];
        let results = settings.geocoder.batch_reverse_geocode(
            &inputs,
            &settings.priority_list,
            &settings.lang,
        );
        println!("{}", dump_pretty(&Value::Array(results)));
        return Ok(());
    }

    if cli.lat == 0.0 && cli.lon == 0.0 {
        eprintln!("Error: --lat and --lon required for single mode");
        std::process::exit(1);
    }

    let result = settings.geocoder.reverse_geocode_fallback(
        &Coordinates::new(cli.lat, cli.lon),
        &settings.priority_list,
        &settings.lang,
    );
    println!("{}", dump_pretty(&result));

    Ok(())
}

fn process_folder(folder: &Path, recursive: bool, settings: &Settings) {
    if !folder.is_dir() {
        eprintln!(
            "Folder does not exist or is not a directory: {}",
            folder.display()
        );
        return;
    }

    let files = collect_images(folder, recursive);
    files
        .par_iter()
        .for_each(|path| process_image_file(path, settings));
}

fn process_image_file(path: &Path, settings: &Settings) {
    println!("Processing: {}", path.display());

    let metadata = match Metadata::open(path) {
        Ok(metadata) => metadata,
        Err(error) => {
            eprintln!("  Unable to open image: {} ({error})", path.display());
            return;
        }
    };

    if let Some(stem) = path.file_stem().and_then(|value| value.to_str()) {
        if !stem.is_empty() {
            let title = stem.replace('_', " ");
            set_tag(
                &metadata,
                "Xmp.dc.title",
                &format!("lang=\"x-default\" {title}"),
            );
        }
    }

    let mut address_english = String::new();
    let mut address_local = String::new();
    let mut country_code = String::new();

    let has_gps = metadata.has_tag("Exif.GPSInfo.GPSLatitude")
        && metadata.has_tag("Exif.GPSInfo.GPSLongitude");

    if !has_gps {
        println!("  No GPS EXIF found, skipping reverse-geocode.");
    } else {
        let latitude_value = metadata
            .get_tag_string("Exif.GPSInfo.GPSLatitude")
            .unwrap_or_default();
        let longitude_value = metadata
            .get_tag_string("Exif.GPSInfo.GPSLongitude")
            .unwrap_or_default();
        let latitude_ref = read_optional_tag(&metadata, "Exif.GPSInfo.GPSLatitudeRef");
        let longitude_ref = read_optional_tag(&metadata, "Exif.GPSInfo.GPSLongitudeRef");

        match (
            parse_exif_gps_to_decimal(&latitude_value, latitude_ref.as_deref()),
            parse_exif_gps_to_decimal(&longitude_value, longitude_ref.as_deref()),
        ) {
            (Some(latitude), Some(longitude)) => {
                let result = settings.cached_geocode(
                    &Coordinates::new(latitude, longitude),
                    &settings.priority_list,
                );

                if let Some(payload) = result.get("result") {
                    address_english = string_field(payload, "address_english");
                    address_local = string_field(payload, "address_local");
                    country_code = string_field(payload, "country_code");

                    if !country_code.is_empty() {
                        set_tag(&metadata, "Iptc.Application2.CountryCode", &country_code);
                        set_tag(&metadata, "Xmp.photoshop.CountryCode", &country_code);

                        if settings.geocoder.configs().contains_key("country_info") {
                            let country_coordinates = Coordinates {
                                latitude,
                                longitude,
                                country_code: country_code.clone(),
                            };
                            let country_result = settings.cached_geocode(
                                &country_coordinates,
                                &["country_info".to_string()],
                            );

                            if let Some(data) = country_result
                                .get("result")
                                .and_then(|result| result.get("data"))
                            {
                                set_tag_from_json(
                                    &metadata,
                                    "Xmp.photoshop.Continent",
                                    data,
                                    "continents",
                                );
                                set_tag_from_json(
                                    &metadata,
                                    "Xmp.photoshop.Country",
                                    data,
                                    "name_common",
                                );
                                set_tag_from_json(&metadata, "Xmp.photoshop.Cca2", data, "cca2");
                                set_tag_from_json(&metadata, "Xmp.photoshop.Cca3", data, "cca3");
                                set_tag_from_json(
                                    &metadata,
                                    "Xmp.photoshop.Capital",
                                    data,
                                    "capital",
                                );
                            }
                        }

                        // RestCountries v3.1 is deprecated (v5 needs an API
                        // key), so fill missing tags from the bundled data.
                        fill_country_tags_from_local(&metadata, settings, &country_code);
                    }

                    // The C++ code looked at `attributes`, but the JSON document
                    // stores them under `details`. Accept both (fixes the
                    // missing state/city tags).
                    let attributes = payload.get("attributes").or_else(|| payload.get("details"));

                    if let Some(attributes) = attributes {
                        if let Some(country) = attributes.get("country").and_then(Value::as_str) {
                            if !metadata.has_tag("Xmp.photoshop.Country") {
                                set_tag(&metadata, "Xmp.photoshop.Country", country);
                            }
                            set_tag(&metadata, "Iptc.Application2.CountryName", country);
                        }
                        if let Some(state) = attributes.get("state").and_then(Value::as_str) {
                            set_tag(&metadata, "Xmp.photoshop.State", state);
                            set_tag(&metadata, "Iptc.Application2.ProvinceState", state);
                        }
                        if let Some(city) = attributes.get("city").and_then(Value::as_str) {
                            set_tag(&metadata, "Xmp.photoshop.City", city);
                            set_tag(&metadata, "Iptc.Application2.City", city);
                        }
                    }
                }

                let timezone = if settings.geocoder.configs().contains_key("timezone") {
                    let timezone_result = settings.cached_geocode(
                        &Coordinates::new(latitude, longitude),
                        &["timezone".to_string()],
                    );
                    timezone_result
                        .get("result")
                        .and_then(|result| result.get("data"))
                        .and_then(|data| data.get("timezone_id"))
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string()
                } else {
                    String::new()
                };
                set_tag(&metadata, "Xmp.photoshop.Timezone", &timezone);

                if !address_english.is_empty() {
                    set_tag(&metadata, "Xmp.dc.AddressEnglish", &address_english);
                }
                if !address_local.is_empty() {
                    set_tag(&metadata, "Xmp.dc.AddressLocal", &address_local);
                }
                if !country_code.is_empty() {
                    set_tag(&metadata, "Xmp.dc.CountryCode", &country_code);
                }
            }
            _ => eprintln!("  Failed to parse GPS coordinates for {}", path.display()),
        }
    }

    if let Some(copyright) = &settings.copyright {
        // Xmp.plus.CopyrightOwner is a sequence: clear it first so repeated
        // runs replace the owner instead of appending.
        metadata.clear_tag("Xmp.plus.CopyrightOwner");
        for tag in [
            "Exif.Image.Copyright",
            "Iptc.Application2.Copyright",
            "Xmp.dc.rights",
            "Xmp.plus.CopyrightOwner",
        ] {
            set_tag(&metadata, tag, copyright);
        }
        println!("  Wrote copyright metadata.");
    }

    if let Err(error) = metadata.save_to_file(path) {
        eprintln!("  Error writing metadata for {}: {error}", path.display());
        return;
    }

    if settings.rename {
        match get_image_timestamp(path, &metadata) {
            Ok(timestamp) => rename_image(path, &timestamp),
            Err(error) => eprintln!(
                "  Could not determine timestamp for {}: {error}",
                path.display()
            ),
        }
    }
}

fn read_optional_tag(metadata: &Metadata, tag: &str) -> Option<String> {
    if metadata.has_tag(tag) {
        metadata.get_tag_string(tag).ok()
    } else {
        None
    }
}

fn string_field(value: &Value, key: &str) -> String {
    value
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string()
}

fn set_tag(metadata: &Metadata, tag: &str, value: &str) {
    if let Err(error) = metadata.set_tag_string(tag, value) {
        eprintln!("  Could not write {tag}: {error}");
    }
}

fn set_tag_from_json(metadata: &Metadata, tag: &str, container: &Value, key: &str) {
    if let Some(value) = container.get(key).and_then(Value::as_str) {
        set_tag(metadata, tag, value);
    }
}

fn fill_country_tags_from_local(metadata: &Metadata, settings: &Settings, country_code: &str) {
    let local = settings.country.get_country(country_code);
    if local
        .as_object()
        .map(|object| object.is_empty())
        .unwrap_or(true)
    {
        return;
    }

    let set_missing = |tag: &str, value: Option<&str>| {
        if !metadata.has_tag(tag) {
            if let Some(value) = value {
                set_tag(metadata, tag, value);
            }
        }
    };

    let uppercase_code = country_code.to_uppercase();

    set_missing(
        "Xmp.photoshop.Continent",
        local.get("region").and_then(Value::as_str),
    );
    set_missing(
        "Xmp.photoshop.Country",
        local.get("name.common").and_then(Value::as_str),
    );
    set_missing("Xmp.photoshop.Cca2", Some(uppercase_code.as_str()));
    set_missing(
        "Xmp.photoshop.Cca3",
        local.get("cca3").and_then(Value::as_str),
    );
    set_missing(
        "Xmp.photoshop.Capital",
        local.get("capital").and_then(Value::as_str),
    );
}

fn rename_image(path: &Path, timestamp: &str) {
    let extension = path
        .extension()
        .map(|value| value.to_string_lossy().to_lowercase())
        .unwrap_or_default();

    let file_name = if extension.is_empty() {
        timestamp.to_string()
    } else {
        format!("{timestamp}.{extension}")
    };
    let mut new_path = path.with_file_name(file_name);
    let mut counter = 1;

    while new_path.exists() && new_path.as_path() != path {
        let candidate = if extension.is_empty() {
            format!("{timestamp}_{counter}")
        } else {
            format!("{timestamp}_{counter}.{extension}")
        };
        new_path = path.with_file_name(candidate);
        counter += 1;
    }

    if new_path.as_path() != path {
        match fs::rename(path, &new_path) {
            Ok(()) => println!(
                "  Renamed: {} -> {}",
                display_file_name(path),
                display_file_name(&new_path)
            ),
            Err(error) => eprintln!("  Could not rename {}: {error}", path.display()),
        }
    }
}

fn display_file_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string())
}

#[cfg(test)]
mod tests {
    use super::parse_list;

    #[test]
    fn parses_priority_lists() {
        assert_eq!(
            parse_list("opencage, nominatim ,google"),
            vec!["opencage", "nominatim", "google"]
        );
        assert!(parse_list(" , ").is_empty());
    }
}
