# JSON schemas

## Geocoding (dual language)

`reverse_geocode_json` returns an object with `meta` and `result`.

```json
{
  "meta": {
    "api": "nominatim",
    "type": "geocoding",
    "latitude": 48.137154,
    "longitude": 11.576124,
    "languages": {
      "default": "en",
      "local": "de"
    }
  },
  "result": {
    "address_english": "Marienplatz, ... Germany",
    "address_local": "Marienplatz, ... Deutschland",
    "country_code": "de",
    "details": {
      "city": "Munich",
      "country": "Germany",
      "state": "Bavaria"
    },
    "english": {
      "language": "en",
      "address": "Marienplatz, ... Germany",
      "country_code": "de",
      "details": {
        "city": "Munich",
        "country": "Germany",
        "state": "Bavaria"
      }
    },
    "local": {
      "language": "de",
      "address": "Marienplatz, ... Deutschland",
      "country_code": "de",
      "details": {
        "city": "München",
        "country": "Deutschland",
        "state": "Bayern"
      }
    }
  }
}
```

| Field | Description |
| --- | --- |
| `meta.api` | Configured API name |
| `meta.type` | `geocoding` |
| `meta.languages.default` | Always `en` |
| `meta.languages.local` | Language used for the second lookup |
| `result.address_english` | English address (legacy field) |
| `result.address_local` | Local address (legacy field) |
| `result.country_code` | Country code from the English lookup |
| `result.details` | English attributes (legacy field) |
| `result.english` | Full English result |
| `result.local` | Full local result |

`result.english` and `result.local` always have the same shape:

| Field | Description |
| --- | --- |
| `language` | Language code |
| `address` | Address text from the provider |
| `country_code` | Country code from that lookup |
| `details` | Provider attributes for that language |

If no distinct local language can be determined, `result.local` mirrors
`result.english` and no second request is made.

The C API returns this document as `json_full`.

## Info providers

`type = info` keeps the single-request shape:

```json
{
  "meta": {
    "api": "openweather",
    "type": "info",
    "latitude": 48.137,
    "longitude": 11.576
  },
  "result": {
    "title": "München",
    "summary": "Bedeckt",
    "country_code": "DE",
    "data": {
      "condition": "Bedeckt",
      "temp": "-0.400000",
      "humidity": "90"
    }
  }
}
```

## Local country data (`country`)

```json
{
  "meta": {
    "api": "country",
    "type": "info",
    "latitude": 1.0,
    "longitude": 2.0
  },
  "result": {
    "title": "Federal Republic of Germany",
    "summary": "Germany",
    "country_code": "DE",
    "data": {
      "capital": "Berlin",
      "cca2": "DE",
      "cca3": "DEU",
      "continents": "Europe",
      "flag": "🇩🇪",
      "flag_unicode": "U+1F1E9 U+1F1EA",
      "flag_url": "https://github.com/lipis/flag-icons/blob/main/flags/4x3/de.svg",
      "name.common": "Germany",
      "name.official": "Federal Republic of Germany",
      "name_common": "Germany",
      "name_official": "Federal Republic of Germany",
      "region": "Europe",
      "subregion": "Western Europe"
    }
  }
}
```

## `country_info` dummy

The retired adapter returns an empty, successful result:

```json
{
  "meta": {
    "api": "country_info",
    "type": "info",
    "latitude": 1.0,
    "longitude": 2.0
  },
  "result": {
    "title": "",
    "summary": "",
    "country_code": "",
    "data": {}
  }
}
```

It never hits the network and never consumes quota.

## Fallback errors

If every provider in the priority list fails:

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

Local adapters do not produce this error unless `country` has no country code;
in that case the configuration error is included in `details`.

## Notes

- Attributes are stored in sorted order (`BTreeMap`).
- Numeric attributes follow the C++ formatting rules; most adapters use six
  decimal places (`std::to_string(double)`).
- The `local` object is only added for geocoding results, not for `info`.
