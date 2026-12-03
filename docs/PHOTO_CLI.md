# Photo geotagging CLI (`reverse-geo-batch`)

Port of the C++ `reverse_geo_batch` tool. It reads GPS EXIF data,
reverse-geocodes each photo and writes address/country/timezone metadata.

License: **GPL-3.0-or-later**, because it links gexiv2/Exiv2.

## Requirements

- gexiv2:
  - Linux: `sudo apt install libgexiv2-dev`
  - macOS: `brew install gexiv2 && ./scripts/setup-gexiv2-macos.sh`
- A configuration with at least one geocoding provider.
- Optional: a `[timezone]` section for the timezone tag.

The gexiv2 wrapper supports both the pre-0.15 ABI (`gexiv2_metadata_free`) and
the 0.15+ ABI (`GObject` + `GError`).

## Usage

```bash
# process a folder
cargo run -p reverse-geo-batch -- --config re-geocode.ini \
  --folder ./photos --rekursive --rename --copyright "© 2026"

# single coordinate (geocoding only)
cargo run -p reverse-geo-batch -- --config re-geocode.ini \
  --lat 48.137 --lon 11.576 --api nominatim

# demo batch
cargo run -p reverse-geo-batch -- --config re-geocode.ini --batch
```

Flags:

| Flag | Description |
| --- | --- |
| `--config` | INI path (default `re-geocode.ini`) |
| `--folder` | Folder to scan |
| `--rekursive` | Scan subfolders |
| `--rename` | Rename files by timestamp |
| `--copyright` | Write copyright into EXIF/IPTC/XMP |
| `--strategy` | Comma-separated provider list |
| `--api` | Single provider (overrides strategy) |
| `--lang` | Local language override |
| `--lat`, `--lon`, `--batch` | Non-photo modes |

Supported files: `.jpg`, `.jpeg`, `.tif`, `.tiff`, `.png` (case-insensitive).

## Per-image flow

1. Open the file with gexiv2.
2. Write `Xmp.dc.title` from the filename (underscores become spaces,
   `lang="x-default"`).
3. Read GPS EXIF (`GPSLatitude`/`GPSLongitude` and refs).
4. If GPS exists: run the English + local reverse geocoding.
5. Look up country data in the bundled `countries.json`.
6. Optionally fetch the timezone.
7. Optionally write the copyright.
8. Save metadata.
9. Optionally rename the file.

If no GPS is present, the reverse-geocoding step is skipped; title, copyright
and save still happen.

## Written metadata

### Address

| Field | Source |
| --- | --- |
| `Xmp.dc.AddressEnglish` | English reverse-geocoding address |
| `Xmp.dc.AddressLocal` | Local reverse-geocoding address |
| `Xmp.dc.CountryCode` | Country code from geocoding |

### Country (bundled `countries.json`)

| Field | Source |
| --- | --- |
| `Xmp.photoshop.Country` | `name.common` |
| `Xmp.photoshop.Cca2` | `cca2` (upper case) |
| `Xmp.photoshop.Cca3` | `cca3` |
| `Xmp.photoshop.Capital` | `capital` |
| `Xmp.photoshop.Continent` | `region` |
| `Xmp.photoshop.FlagUnicode` | `emoji_flags.json` (`emojiUnicode`) |
| `Xmp.photoshop.CountryCode` | country code from geocoding |
| `Iptc.Application2.CountryCode` | country code from geocoding |
| `Iptc.Application2.CountryName` | English `country` detail |

### English details (standard fields)

| Field | Source |
| --- | --- |
| `Xmp.photoshop.State` | English `state` |
| `Xmp.photoshop.City` | English `city` |
| `Iptc.Application2.ProvinceState` | English `state` |
| `Iptc.Application2.City` | English `city` |

### Local details (additional XMP fields)

| Field | Source |
| --- | --- |
| `Xmp.photoshop.CountryLocal` | local `country` |
| `Xmp.photoshop.StateLocal` | local `state` |
| `Xmp.photoshop.CityLocal` | local `city` |

### Other

| Field | Source |
| --- | --- |
| `Xmp.photoshop.Timezone` | GeoNames timezone (empty if not configured/failed) |
| `Exif.Image.Copyright` | `--copyright` |
| `Iptc.Application2.Copyright` | `--copyright` |
| `Xmp.dc.rights` | `--copyright` |
| `Xmp.plus.CopyrightOwner` | `--copyright` |

The tool reads but does not modify original GPS tags or `DateTimeOriginal`.

## Local language

Without `--lang`, the local language is derived from the country code returned
by the English lookup:

- `cn` → `zh-CN`
- `de`/`at`/`ch` → `de`
- `fr` → `fr`, `es` → `es`, `jp` → `ja`, … (see `language_from_country`)

With a valid `--lang`, that language is used. Invalid overrides fall back to
the country mapping. If the local language is English, the English result is
reused without a second request.

## Rename

`--rename` uses the first available timestamp:

1. `Exif.GPSInfo.GPSDateStamp` + `Exif.GPSInfo.GPSTimeStamp`
2. `Exif.Photo.DateTimeOriginal`
3. File modification time (UTC)

The new name is `YYYY-MM-DD_HHMMSS.<ext>`; an existing file gets `_1`, `_2`, …
appended.

## Parallelism and cache

- Files in a folder are processed in parallel with `rayon`.
- An LRU cache (1024 entries) keyed by latitude/longitude, first provider and
  language avoids duplicate lookups.

## Country data

No country API is queried. The country tags come from
`crates/regeocode/data/countries.json` and `emoji_flags.json`.
`country_info` is not used by this tool.
