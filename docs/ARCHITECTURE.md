# Architecture

## Workspace

| Crate | Type | Purpose |
| --- | --- | --- |
| `regeocode` | library (`rlib` + `cdylib`) | Core geocoding, adapters, quota, C API |
| `regeocode-cli` | binary | Command-line reverse geocoding |
| `reverse-geo-batch` | binary (GPL-3.0-or-later) | Photo geotagging using gexiv2/Exiv2 |

## Request flow

```mermaid
flowchart TD
    A[CLI / C API / photo CLI] --> B[ReverseGeocoder]
    B --> C{Local adapter?}
    C -- Adapter = country --> D[Bundled countries.json]
    C -- Adapter = country_info --> E[Empty dummy, no network]
    C -- remote adapter --> F[Daily quota]
    F --> G[Render URI and Authorization header]
    G --> H[HttpClient]
    H --> I[Adapter parses the response]
    I --> J[AddressResult / JSON]
```

## Local adapters

These adapters never perform an HTTP request and never consume quota.

### `country`

Resolves a country code against the bundled `crates/regeocode/data/countries.json`.

- Country code source: `Coordinates.country_code`, otherwise the section's
  `API-Key` is used as the default country code.
- Returns `AddressResult` with:
  - `address_english` = official name
  - `address_local` = common name
  - `country_code` = `cca2`
  - `attributes` = all string fields of the country entry, including
    `capital`, `cca2`, `cca3`, `region`, `subregion`, `flag`,
    `flag_unicode`, `flag_url`, `name.common`, `name.official`, plus the
    aliases `name_common`, `name_official` and `continents` (= region).
- If no country code can be resolved, the call fails with a configuration
  error. A fallback chain then tries the next provider.

### `country_info`

A no-op dummy for the retired RestCountries API. It returns an empty
`AddressResult` (`""`/`{}`) and never hits the network. It exists so old
configurations keep working; use `country` for real local data.

## Remote adapters

Remote adapters implement the `Adapter` trait:

```rust
pub trait Adapter: Send + Sync {
    fn name(&self) -> &str;
    fn parse_response(&self, response_body: &str) -> Result<AddressResult>;
}
```

The core:

1. Looks up the API config by name.
2. Handles local adapters (`country`, `country_info`).
3. Checks the daily quota.
4. Renders the URI template and optional `Authorization` header.
5. Performs the GET request through `HttpClient`.
6. Rejects non-2xx responses (`599` is used for transport errors).
7. Calls the adapter's `parse_response`.

## Bilingual geocoding

For `type = geocoding`, `reverse_geocode_json` performs two lookups:

1. **English** (`lang=en`).
2. **Local**:
   - a valid `--lang` override is used as-is; or
   - the language is derived from the country code returned by the English
     lookup, using the bundled GeoNames table
     (`crates/regeocode/data/countryInfo.txt`): the first (most spoken)
     language, primary subtag only (`de-CH` → `de`, `nl-BE` → `nl`), except
     Chinese, which keeps its region (`zh-CN`, `zh-TW`);
   - countries the GeoNames table does not cover (e.g. `AQ`) fall back to the
     legacy built-in table, then to `en`.

If the local language is `en` (or no country code is available), the second
request is skipped and `result.local` mirrors `result.english`.

The JSON keeps the legacy top-level fields and adds:

- `meta.languages = { default: "en", local: "<code>" }`
- `result.english = { language, address, country_code, details }`
- `result.local = { language, address, country_code, details }`

The top-level `details` remain the English details. `result.local.details`
contains the local attributes (for example `München`/`Bayern`/`Deutschland`).

`type = info` providers keep the single-request `title`/`summary`/`data`
shape.

## Fallback and quota

- A priority list (`--strategy` or `--api` on the CLI) is tried in order.
- Each failed provider logs a warning to stderr. If all fail, the result is:

```json
{
  "error": "All providers failed",
  "last_attempt": {
    "error": "Provider failed",
    "provider": "google",
    "details": "HTTP error: 503"
  }
}
```

- The quota manager stores `{ "<api>": { "date": "YYYY-MM-DD", "count": N } }`
  in a JSON file. Counters reset on the next local day.
- `daily-limit = 0` means unlimited and does not touch the state file.
- The manager is protected by a `Mutex` and is safe for parallel batch
  processing.
- Remote lookups consume quota; local adapters do not.

## Batch processing

`batch_reverse_geocode` maps the coordinates with `rayon`'s parallel iterator.
Results preserve the input order.

## HTTP

`HttpClient` is a trait so tests can inject fakes. `ReqwestHttpClient` uses
`reqwest` in blocking mode:

- User agent: `regeocode-rust/1.0`
- Timeout: per request; `0` means no timeout
- Transport errors: status `599` with the error text as body
- Optional headers: `Authorization` is built from the config template

## Configuration loading

`ConfigLoader` reads an INI file:

- `[config]` → quota file
- `[strategies]` / `[general]` → ignored by the loader (the CLI takes the
  strategy explicitly)
- other sections → APIs
- `country` / `country_info` sections do not require `URI` or `API-Key`
- first section with a duplicate name wins

URI and header templates use `minijinja` syntax: `{{ latitude }}`,
`{{ longitude }}`, `{{ apikey }}`, `{{ lang }}`, `{{ country_code }}`.

## C API

The `regeocode` crate builds a `cdylib` and exports the same C ABI as the C++
implementation (`geocoder_new`, `geocoder_free`, `geocoder_lookup`,
`geocoder_result_free`). See [C API](C_API.md).

## Photo CLI

`reverse-geo-batch` is a separate GPL-3.0-or-later binary:

- reads GPS EXIF with a minimal gexiv2 FFI wrapper (supports gexiv2 < 0.15 and
  ≥ 0.15),
- reverse-geocodes each photo with the library,
- writes XMP/IPTC/EXIF fields (`Xmp.photoshop.Continent` comes from the
  GeoNames continent code, while the JSON attribute `continents` still mirrors
  the `countries.json` region),
- optionally renames files and writes a copyright,
- processes folders in parallel with `rayon` and an LRU cache.

See [Photo CLI](PHOTO_CLI.md).

## Threading

- `ReverseGeocoder` is `Sync`: configs and adapters are immutable, the quota
  manager uses a `Mutex`, and the HTTP client is thread-safe.
- `rayon` is used for batch lookups and folder processing.
- The photo CLI creates one `Metadata` object per image inside the worker
  thread.
