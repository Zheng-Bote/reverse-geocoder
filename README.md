# re-geocode (Rust port)

A Rust port of the [re-geocode](https://github.com/Zheng-Bote/geocoding) C++
reverse geocoding library. It unifies multiple reverse geocoding providers
behind a single facade with fallback strategies, daily quota management,
dual-language lookups and parallel batch processing.

## Documentation

- [Architecture](docs/ARCHITECTURE.md)
- [Configuration reference](docs/CONFIGURATION.md)
- [JSON schemas](docs/JSON.md)
- [C API](docs/C_API.md)
- [Photo geotagging CLI](docs/PHOTO_CLI.md)
- [Changelog](CHANGELOG.md)

## Layout

```
.
├── Cargo.toml                 # workspace
├── README.md
├── CHANGELOG.md
├── docs/                      # architecture, configuration, JSON, C API, photo CLI
├── include/regeocode/         # C API header
├── examples/python_capi.py    # Python ctypes example
├── scripts/                   # macOS gexiv2 setup
└── crates/
    ├── regeocode/             # library
    │   ├── data/countries.json
    │   ├── data/emoji_flags.json
    │   ├── data/countryInfo.txt  # GeoNames (CC BY 4.0)
    │   └── src/
    │       ├── core.rs        # ReverseGeocoder, Coordinates
    │       ├── geonames.rs    # bundled GeoNames continent/language lookups
    │       ├── config.rs      # INI loader + {{ }} URI templates
    │       ├── quota.rs       # persistent daily quota
    │       ├── http.rs        # HttpClient trait + reqwest impl
    │       ├── capi.rs        # C ABI (cdylib)
    │       └── adapter/       # one module per provider
    ├── regeocode-cli/         # binary `regeocode-cli`
    └── reverse-geo-batch/     # photo geotagging CLI (GPL)
        └── src/
            ├── gexiv2.rs      # minimal gexiv2 FFI wrapper
            └── geo.rs         # GPS, timestamp and file helpers
```

The crate builds both an `rlib` and a `cdylib`, so the C API artifacts are
named like the original C++ library: `libregeocode.dylib` (macOS) or
`libregeocode.so` (Linux). The header lives in
[`include/regeocode/re_geocode_c_api.h`](include/regeocode/re_geocode_c_api.h).

## Build and test

The photo geotagging crate links against gexiv2:

- Linux: `sudo apt install libgexiv2-dev`
- macOS: `brew install gexiv2 && ./scripts/setup-gexiv2-macos.sh`

```bash
cargo build --release
cargo test --all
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
`country_code`. An optional `Authorization` key adds an HTTP header for
providers that require one (e.g. `Authorization = Bearer {{ apikey }}`).

## CLI

```bash
# single lookup with a fallback strategy
cargo run -p regeocode-cli -- --lat 48.137 --lon 11.576 \
  --strategy "nominatim, google, opencage"

# single provider
cargo run -p regeocode-cli -- --lat 48.137 --lon 11.576 --api nominatim --lang de

# country lookup (bundled data, no network)
cargo run -p regeocode-cli -- --lat 1 --lon 2 --api country --country DE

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
See [C API](docs/C_API.md) for memory ownership and examples.

## Photo geotagging CLI

`reverse-geo-batch` ports the C++ `reverse_geo_batch` tool: it reads GPS EXIF
data, reverse-geocodes it and writes address/country/timezone metadata.

```bash
cargo run -p reverse-geo-batch -- --config re-geocode.ini \
  --folder ./photos --rekursive --rename --copyright "© 2026"
```

Flags: `--folder`, `--rekursive`, `--rename`, `--copyright`; the single-lookup
and `--batch` modes are available as well. See
[Photo CLI](docs/PHOTO_CLI.md) for the full field list, rename rules and
language derivation.

Written fields:

- `Xmp.dc.title` (from the filename)
- `Xmp.dc.AddressEnglish`, `Xmp.dc.AddressLocal`, `Xmp.dc.CountryCode`
- `Xmp.photoshop.Country`, `CountryCode`, `State`, `City`, `Continent`,
  `Cca2`, `Cca3`, `Capital`, `Timezone`, `FlagUnicode`
- `Xmp.photoshop.CountryLocal`, `StateLocal`, `CityLocal` (from the local
  reverse-geocoding result; the standard fields stay English)
- `Iptc.Application2.CountryName`, `ProvinceState`, `City`, `CountryCode`,
  `Copyright`
- `Exif.Image.Copyright`, `Xmp.dc.rights`, `Xmp.plus.CopyrightOwner`

Country tags are filled from the bundled country data (no network
request); `Xmp.photoshop.Continent` uses the GeoNames continent (e.g.
`North America` for US). The timezone tag requires a GeoNames username in the
`timezone` section; otherwise it is written empty.

## Dual-language results

For `type = geocoding`, the library performs an English lookup first and then a
local-language lookup derived from the returned country code with the bundled
GeoNames table (e.g. `cn` → `zh-CN`, `be` → `nl`). The existing fields stay
compatible, and the JSON additionally contains full `english` and `local`
objects:

```json
{
  "meta": {
    "api": "nominatim",
    "type": "geocoding",
    "latitude": 48.137,
    "longitude": 11.576,
    "languages": { "default": "en", "local": "de" }
  },
  "result": {
    "address_english": "...",
    "address_local": "...",
    "country_code": "de",
    "details": { "...": "English details" },
    "english": {
      "language": "en",
      "address": "...",
      "country_code": "de",
      "details": { "...": "English details" }
    },
    "local": {
      "language": "de",
      "address": "...",
      "country_code": "de",
      "details": { "...": "Local details" }
    }
  }
}
```

`info` providers keep their single-request `title`/`summary`/`data` shape. If
the local language is English (or no country code is available), `local`
mirrors `english` and no redundant second request is made. See
[JSON schemas](docs/JSON.md) for all result shapes.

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
| `country`      | local     | Bundled countries.json (no network)  |
| `country_info` | local     | No-op dummy, empty result (no network) |

The library additionally ships a local `CountryAdapter` backed by the bundled
`data/countries.json`; `data/emoji_flags.json` adds a `flag_unicode` attribute.
Country data is based on [mledoze/countries](https://github.com/mledoze/countries).
The continent name and the local language come from the GeoNames country table
`data/countryInfo.txt` (country information © GeoNames, [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/),
source: <https://download.geonames.org/export/dump/countryInfo.txt>), the same
table desktop-gallery uses, so both tools write identical values.
The bundled copy is kept byte-identical (CRLF) and pinned by SHA-256
`79f8f59ea01cbb40438bf1856dd6c2ff201f03f8fc72d0530b2646aaf603ef04`.

## Compatibility notes

- The legacy JSON fields match the C++ implementation (`meta` plus `result`;
  `details` for geocoding, `data` for info providers). Geocoding additionally
  exposes `meta.languages` and full `result.english`/`result.local` objects.
- Fallback warning/error messages and the `599` transport error code are
  preserved.
- Floating point attributes are formatted like C++ `std::to_string(double)`
  (six decimal places).
- The photo CLI reads state/city from `details` (the C++ code looked at the
  nonexistent `attributes` key) and uses the valid IPTC datasets
  `CountryName`/`ProvinceState` instead of `Country`/`State`.
- The gexiv2 wrapper supports both the pre-0.15 and 0.15+ ABIs.
- `country` resolves locally from the bundled `countries.json`;
  `country_info` is a no-op stub that always returns an empty result. Neither
  performs a network request. `emoji_flags.json` contributes `flag_unicode`.
- Geocoding JSON keeps the legacy fields and adds `meta.languages` plus full
  `result.english` / `result.local` objects. The photo CLI writes the local
  state/city/country to `StateLocal`/`CityLocal`/`CountryLocal`.
- `Xmp.photoshop.Continent` uses the GeoNames continent (`North America`,
  `South America`, …), matching desktop-gallery; the JSON attribute
  `continents` keeps the `countries.json` region for compatibility. The local
  language is derived from the GeoNames table (primary subtag; Chinese keeps
  its region), e.g. BE → `nl`, PL → `pl`, BR → `pt`.

## License

- `regeocode` (library) and `regeocode-cli`: **MIT**
- `reverse-geo-batch`: **GPL-3.0-or-later**, because gexiv2/Exiv2 are GPL.
  See [`crates/reverse-geo-batch/LICENSE`](crates/reverse-geo-batch/LICENSE).
