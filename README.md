# re-geocode (Rust port)

A Rust port of the [re-geocode](https://github.com/Zheng-Bote/geocoding) C++
reverse geocoding library. It unifies multiple reverse geocoding providers
behind a single facade with fallback strategies, daily quota management,
dual-language lookups and parallel batch processing.

## Layout

```
.
├── Cargo.toml                 # workspace
└── crates/
    ├── regeocode/             # library
    │   ├── data/countries.json
    │   └── src/
    │       ├── core.rs        # ReverseGeocoder, Coordinates
    │       ├── config.rs      # INI loader + {{ }} URI templates
    │       ├── quota.rs       # persistent daily quota
    │       ├── http.rs        # HttpClient trait + reqwest impl
    │       ├── capi.rs        # C ABI (cdylib)
    │       └── adapter/       # one module per provider
    └── regeocode-cli/         # binary `regeocode-cli`
```

The crate builds both an `rlib` and a `cdylib`, so the C API artifacts are
named like the original C++ library: `libregeocode.dylib` (macOS) or
`libregeocode.so` (Linux). The header lives in
[`include/regeocode/re_geocode_c_api.h`](include/regeocode/re_geocode_c_api.h).

## Build and test

```bash
cargo build --release
cargo test
cargo clippy --all-targets -- -D warnings
```

## Configuration

The INI format is compatible with the C++ implementation:

```ini
[config]
quota-file = quota_status.json

[nominatim]
URI = https://nominatim.openstreetmap.org/reverse?lat={{ latitude }}&lon={{ longitude }}&format=json&accept-language={{ lang }}
API-Key =
Adapter = nominatim
daily-limit = 100
timeout = 60
type = geocoding
```

See [`re-geocode.ini.example`](re-geocode.ini.example) for a complete file.
Template variables are `latitude`, `longitude`, `apikey`, `lang` and
`country_code`.

## CLI

```bash
# single lookup with a fallback strategy
cargo run -p regeocode-cli -- --lat 48.137 --lon 11.576 \
  --strategy "nominatim, google, opencage"

# single provider
cargo run -p regeocode-cli -- --lat 48.137 --lon 11.576 --api nominatim --lang de

# demo batch
cargo run -p regeocode-cli -- --batch --strategy nominatim
```

## C API

```bash
cargo build --release -p regeocode
# -> target/release/libregeocode.dylib (macOS) / libregeocode.so (Linux)

python3 examples/python_capi.py --config re-geocode.ini \
  --lat 48.137154 --lon 11.576124 --api nominatim --lang de
```

The ABI matches the C++ version: `geocoder_new`, `geocoder_free`,
`geocoder_lookup` and `geocoder_result_free`, with `geocode_result_t`
(`address_english`, `address_local`, `country_code`, `json_full`, `success`).
Empty strings are returned as `NULL`, and `success` is `0` on errors.

## Supported adapters

| Adapter        | Type      | Description                          |
| -------------- | --------- | ------------------------------------ |
| `nominatim`    | geocoding | OpenStreetMap Nominatim              |
| `google`       | geocoding | Google Maps Geocoding                |
| `opencage`     | geocoding | OpenCage Data                        |
| `bing`         | geocoding | Azure Maps / Bing                    |
| `timezone`     | info      | GeoNames timezone                    |
| `nearbyWikipedia` | info   | GeoNames nearby Wikipedia            |
| `openweather`  | info      | OpenWeather current weather          |
| `pollution`    | info      | OpenWeather air pollution            |
| `tides`        | info      | Tides API                            |
| `marea_tides`  | info      | Marea tides API                      |
| `seaweather`   | info      | Stormglass sea weather               |
| `country_info` | info      | RestCountries                        |

The library additionally ships a local `CountryAdapter` backed by the bundled
`data/countries.json`.

## Compatibility notes

- The JSON document shape matches the C++ implementation:
  `meta` plus `result` (`details` for geocoding, `data` for info providers).
- Fallback warning/error messages and the `599` transport error code are
  preserved.
- Floating point attributes are formatted like C++ `std::to_string(double)`
  (six decimal places).
- Not ported yet: the photo geotagging CLI (`reverse_geo_batch`).

## License

MIT
