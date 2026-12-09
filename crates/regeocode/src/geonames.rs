//! GeoNames country info lookups backed by the bundled `countryInfo.txt`.
//!
//! The table ships unchanged with the crate (GeoNames, CC BY 4.0; see the
//! README) and is parsed once, lazily, into a map keyed by the upper-case ISO
//! 3166-1 alpha-2 code. It provides the same continent and local-language
//! values as the desktop-gallery tool, so both tools write identical values
//! into `Xmp.photoshop.Continent` and the local-language fields.
//!
//! The file is tab separated; comment lines start with `#`. Column 0 is the
//! ISO 3166-1 alpha-2 code, column 8 the GeoNames continent code and column
//! 15 the comma-separated language list, sorted by number of speakers.
//! Malformed lines are skipped.

use std::collections::HashMap;
use std::sync::LazyLock;

/// One parsed row of the GeoNames country table.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
struct CountryRow {
    /// English continent name, e.g. `Europe`; empty when the continent code
    /// is unknown.
    continent: String,
    /// First, most spoken language of the country, normalised (primary
    /// subtag only; Chinese keeps its region); empty when the table lists no
    /// language.
    language: String,
}

/// Country rows indexed by upper-case alpha-2 code, parsed once.
static COUNTRIES: LazyLock<HashMap<String, CountryRow>> =
    LazyLock::new(|| parse_country_info(include_str!("../data/countryInfo.txt")));

/// English continent name for a country code, e.g. `US` -> `North America`.
///
/// Returns `None` for codes the GeoNames table does not know and for
/// continent codes without an English name. The lookup is case-insensitive.
pub fn continent_for_country(country_code: &str) -> Option<&'static str> {
    match COUNTRIES.get(&country_code.to_uppercase()) {
        Some(row) if !row.continent.is_empty() => Some(row.continent.as_str()),
        _ => None,
    }
}

/// First, most spoken language of a country code, normalised for lookups:
/// only the primary subtag is used (`de-CH` -> `de`, `nl-BE` -> `nl`),
/// Chinese keeps its region (`zh-CN`, `zh-TW`, `zh-HK`).
///
/// Returns `None` when the GeoNames table has no entry or lists no language
/// for the country (e.g. `AQ`); callers decide on a fallback. The lookup is
/// case-insensitive.
pub fn language_for_country(country_code: &str) -> Option<&'static str> {
    match COUNTRIES.get(&country_code.to_uppercase()) {
        Some(row) if !row.language.is_empty() => Some(row.language.as_str()),
        _ => None,
    }
}

/// Parses the tab-separated GeoNames table, skipping comment and malformed
/// lines.
fn parse_country_info(contents: &str) -> HashMap<String, CountryRow> {
    let mut countries = HashMap::new();

    // The bundled file uses CRLF line endings; strip the trailing `\r` before
    // splitting on tabs so no column keeps a carriage return.
    for line in contents.split('\n') {
        let line = line.strip_suffix('\r').unwrap_or(line);
        if line.is_empty() || line.starts_with('#') {
            continue;
        }

        let columns: Vec<&str> = line.split('\t').collect();
        if columns.len() < 16 {
            continue;
        }

        let code = columns[0].to_uppercase();
        if code.is_empty() {
            continue;
        }

        let row = CountryRow {
            continent: continent_name(columns[8]).to_string(),
            language: normalise_language(columns[15].split(',').next().unwrap_or("")),
        };
        countries.insert(code, row);
    }

    countries
}

/// English names of the GeoNames continent codes.
fn continent_name(code: &str) -> &'static str {
    match code {
        "AF" => "Africa",
        "AN" => "Antarctica",
        "AS" => "Asia",
        "EU" => "Europe",
        "NA" => "North America",
        "OC" => "Oceania",
        "SA" => "South America",
        _ => "",
    }
}

/// Language tag for lookups: the primary subtag (`de-CH` -> `de`), except
/// Chinese, where the region selects the script (`zh-CN`, `zh-TW`, `zh-HK`).
fn normalise_language(tag: &str) -> String {
    let tag = tag.trim();
    if tag.starts_with("zh-") {
        tag.to_string()
    } else {
        primary_subtag(tag).to_lowercase()
    }
}

/// Portion of a language tag before the first `-`, lower-cased.
fn primary_subtag(tag: &str) -> &str {
    match tag.find('-') {
        Some(position) => &tag[..position],
        None => tag,
    }
}

#[cfg(test)]
mod tests {
    use super::{continent_name, normalise_language, parse_country_info, primary_subtag};

    #[test]
    fn parse_country_info_handles_crlf_and_skips_invalid_lines() {
        let contents = concat!(
            "# comment\r\n",
            "DE\tGER\t276\tDE\tGermany\tBerlin\t2950159\t83000000\tEU\t.de\tEUR\tEuro\t49\t#\t.*\tde\r\n",
            "malformed\r\n",
            "\r\n",
            "AQ\tATA\t010\tAQ\tAntarctica\t\t6697173\t0\tAN\t.aq\t\t\t672\t#\t.*\t\r\n",
        );

        let countries = parse_country_info(contents);

        assert_eq!(countries.len(), 2);
        assert_eq!(countries["DE"].continent, "Europe");
        assert_eq!(countries["DE"].language, "de");
        assert_eq!(countries["AQ"].continent, "Antarctica");
        assert_eq!(countries["AQ"].language, "");
    }

    #[test]
    fn continent_name_covers_all_geonames_codes() {
        assert_eq!(continent_name("AF"), "Africa");
        assert_eq!(continent_name("AN"), "Antarctica");
        assert_eq!(continent_name("AS"), "Asia");
        assert_eq!(continent_name("EU"), "Europe");
        assert_eq!(continent_name("NA"), "North America");
        assert_eq!(continent_name("OC"), "Oceania");
        assert_eq!(continent_name("SA"), "South America");
        assert_eq!(continent_name("XX"), "");
    }

    #[test]
    fn normalise_language_keeps_chinese_regions() {
        assert_eq!(normalise_language("de-CH"), "de");
        assert_eq!(normalise_language("nl-BE"), "nl");
        assert_eq!(normalise_language("pt-BR"), "pt");
        assert_eq!(normalise_language("pl"), "pl");
        assert_eq!(normalise_language("zh-CN"), "zh-CN");
        assert_eq!(normalise_language("zh-TW"), "zh-TW");
        assert_eq!(normalise_language("zh-HK"), "zh-HK");
        assert_eq!(normalise_language(""), "");
    }

    #[test]
    fn primary_subtag_stops_at_first_dash() {
        assert_eq!(primary_subtag("de-CH"), "de");
        assert_eq!(primary_subtag("de"), "de");
        assert_eq!(primary_subtag(""), "");
    }
}
