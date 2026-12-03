//! Command line interface for the `regeocode` library.

use std::path::PathBuf;
use std::process::ExitCode;

use clap::Parser;
use regeocode::{
    Adapter, BingAdapter, ConfigLoader, Configuration, Coordinates, CountryInfoAdapter,
    GeoNamesTimezoneAdapter, GeoNamesWikipediaAdapter, GoogleAdapter, MareaTidesAdapter,
    NominatimAdapter, OpenCageAdapter, OpenWeatherAdapter, PollutionAdapter, ReqwestHttpClient,
    ReverseGeocoder, SeaWeatherAdapter, TidesAdapter,
};
use serde::Serialize;
use serde_json::Value;

#[derive(Parser, Debug)]
#[command(name = "regeocode-cli", version, about = "Reverse Geocoding CLI")]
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
    #[arg(long, default_value = "nominatim")]
    strategy: String,

    /// API name (overrides strategy)
    #[arg(long, default_value = "")]
    api: String,

    /// Language
    #[arg(long, default_value = "")]
    lang: String,

    /// Country code for templates that need it (e.g. country_info)
    #[arg(long, default_value = "")]
    country: String,

    /// Run a demo batch process
    #[arg(long)]
    batch: bool,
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

fn run(cli: Cli) -> regeocode::Result<()> {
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

    if cli.batch {
        println!("Starting DEMO Batch Processing...");
        let inputs = vec![
            Coordinates::new(48.1351, 11.5820),  // Munich
            Coordinates::new(52.5200, 13.4050),  // Berlin
            Coordinates::new(48.8566, 2.3522),   // Paris
            Coordinates::new(48.2082, 16.3738),  // Vienna
            Coordinates::new(40.7128, -74.0060), // New York
        ];
        let results = geocoder.batch_reverse_geocode(&inputs, &priority_list, &cli.lang);
        println!("{}", dump_pretty(&Value::Array(results)));
        return Ok(());
    }

    if cli.lat == 0.0 && cli.lon == 0.0 {
        eprintln!("Error: --lat and --lon required for single mode");
        std::process::exit(1);
    }

    let mut coordinates = Coordinates::new(cli.lat, cli.lon);
    coordinates.country_code = cli.country.clone();
    let result = geocoder.reverse_geocode_fallback(&coordinates, &priority_list, &cli.lang);
    println!("{}", dump_pretty(&result));

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::parse_list;

    #[test]
    fn parses_comma_separated_list() {
        assert_eq!(
            parse_list("nominatim, google ,opencage"),
            vec!["nominatim", "google", "opencage"]
        );
        assert!(parse_list(" , ").is_empty());
    }
}
