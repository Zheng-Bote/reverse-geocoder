# Configuration reference

The configuration is an INI file. The format is compatible with the original
C++ `re-geocode.ini`; the Rust port adds the optional `Authorization` header
and the local `country` adapter.

## Global section

```ini
[config]
quota-file = quota_status.json
type = config
```

| Key | Default | Description |
| --- | --- | --- |
| `quota-file` | `quota_status.json` | Path to the persistent quota state |

`[strategies]` and `[general]` sections are accepted and ignored by the
loader. Strategies are selected on the command line with `--strategy`
(comma-separated) or overridden with `--api`.

## API sections

Every other section describes one API. The section name is the API name used
by `--api`, the C API and the photo CLI.

```ini
[nominatim]
URI = https://nominatim.openstreetmap.org/reverse?lat={{ latitude }}&lon={{ longitude }}&format=json&accept-language={{ lang }}
API-Key =
Adapter = nominatim
daily-limit = 100
timeout = 60
type = geocoding
```

| Key | Required | Description |
| --- | --- | --- |
| `URI` | remote adapters | Request template |
| `API-Key` | remote adapters | Provider key; for local adapters an optional default country code |
| `Adapter` | no | Adapter name; defaults to the section name |
| `type` | no | `geocoding` (default), `info`, or `config` |
| `timeout` | no | Seconds; default `10`; `0` = no timeout |
| `daily-limit` | no | Requests per day; default `0` = unlimited |
| `Authorization` | no | Optional header template, e.g. `Bearer {{ apikey }}` |

Local adapters (`country`, `country_info`) do not need `URI` or `API-Key`.
The loader therefore accepts minimal sections:

```ini
[country]
Adapter = country
type = info
```

## Template variables

| Variable | Value |
| --- | --- |
| `latitude` | `Coordinates.latitude` |
| `longitude` | `Coordinates.longitude` |
| `apikey` | Section `API-Key` |
| `lang` | Language for the request (`en`, `de`, `zh-CN`, …) |
| `country_code` | `Coordinates.country_code`, or `API-Key` if empty |

Templates use `minijinja` syntax. The same variables are available in the
`Authorization` template.

## Authorization header

```ini
[protected_provider]
URI = https://api.example.com/lookup?q={{ latitude }},{{ longitude }}
API-Key = YOUR_KEY
Authorization = Bearer {{ apikey }}
Adapter = some_adapter
type = geocoding
```

## Local adapters

### `country`

Bundled offline country data from `crates/regeocode/data/countries.json` and
`emoji_flags.json`. No network request, no quota usage.

```ini
[country]
Adapter = country
type = info
# optional default if the caller does not provide a country code:
# API-Key = DE
```

The country code comes from:

- `Coordinates.country_code` (CLI: `--country DE`), or
- `API-Key` as a fallback.

### `country_info`

No-op dummy for the retired RestCountries API. It always returns an empty
result and never performs a request.

```ini
[country_info]
Adapter = country_info
type = info
```

## Provider examples

```ini
[google]
URI = https://maps.googleapis.com/maps/api/geocode/json?latlng={{ latitude }},{{ longitude }}&key={{ apikey }}&language={{ lang }}
API-Key = YOUR_KEY
Adapter = google
daily-limit = 100
timeout = 10
type = geocoding

[openweather]
URI = https://api.openweathermap.org/data/2.5/weather?lat={{ latitude }}&lon={{ longitude }}&appid={{ apikey }}&units=metric&lang={{ lang }}
API-Key = YOUR_KEY
Adapter = openweather
daily-limit = 1000
timeout = 10
type = info

[timezone]
URI = http://api.geonames.org/timezoneJSON?lat={{ latitude }}&lng={{ longitude }}&username={{ apikey }}
API-Key = YOUR_GEONAMES_USER
Adapter = timezone
daily-limit = 1000
timeout = 10
type = info
```

See [`re-geocode.ini.example`](../re-geocode.ini.example) for the complete
example.

## Data files

- `crates/regeocode/data/countries.json` — country metadata (name, ISO codes,
  capital, region, flags).
- `crates/regeocode/data/emoji_flags.json` — emoji and Unicode regional
  indicator sequences, exposed as `flag_unicode`.
- `crates/regeocode/data/countryInfo.txt` — GeoNames country info (CC BY 4.0),
  embedded with `include_str!`; provides the continent and local language.

The private `data/` directory at the repository root is gitignored and is not
needed to build or run the project.
