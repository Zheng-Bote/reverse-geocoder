# Changelog

All notable changes to the Rust port are documented here.

## [0.1.0] - 2026-12-03

### Added

- Rust workspace with the `regeocode` library and `regeocode-cli`.
- Eleven remote adapters: Nominatim, Google, OpenCage, Bing, GeoNames
  timezone/Wikipedia, OpenWeather, Pollution, Tides, Marea Tides, SeaWeather.
- Fallback chains, daily quota management, URI templates, dual-language
  lookups and parallel batch processing.
- Local `country` adapter backed by `data/countries.json` and
  `data/emoji_flags.json` (including `flag_unicode`).
- C API `cdylib` compatible with the C++ `re_geocode_c_api.h`
  (`geocoder_new`, `geocoder_free`, `geocoder_lookup`,
  `geocoder_result_free`).
- Photo geotagging CLI `reverse-geo-batch` with GPS EXIF parsing, XMP/IPTC/EXIF
  writing, `--rename`, `--copyright`, parallel folder processing and an LRU
  cache.
- Dual-language geocoding JSON:
  - `meta.languages`
  - `result.english`
  - `result.local`
  - local photo fields `StateLocal`/`CityLocal`/`CountryLocal`
- Optional `Authorization` header templates in the configuration.
- `--country` option for `regeocode-cli`.
- Offline fixture tests, C API tests, metadata round-trip tests and GitHub
  Actions CI.

### Changed

- `country_info` is now a no-op dummy that returns an empty result without a
  network request. The RestCountries v3.1 API is retired and v5 is paid.
- Local country data is resolved by the `country` adapter.
- The photo CLI uses the bundled country data and writes local detail fields.

### Removed

- The remote RestCountries `country_info` adapter and its network code.

### License

- `regeocode` and `regeocode-cli`: MIT
- `reverse-geo-batch`: GPL-3.0-or-later (gexiv2/Exiv2)
