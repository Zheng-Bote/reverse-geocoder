# C API

The `regeocode` crate builds both an `rlib` (for Rust) and a `cdylib` (for C,
Python, etc.).

```bash
cargo build --release -p regeocode
# macOS: target/release/libregeocode.dylib
# Linux: target/release/libregeocode.so
```

The header is [`include/regeocode/re_geocode_c_api.h`](../include/regeocode/re_geocode_c_api.h).

## Result struct

```c
typedef struct {
  char *address_english;
  char *address_local;
  char *country_code;
  char *json_full;
  int success;
} geocode_result_t;
```

- Empty strings are returned as `NULL`.
- `success` is `1` on success and `0` on errors.
- `json_full` contains the complete JSON document (including
  `meta.languages` and `result.english`/`result.local` for geocoding).

## Functions

```c
geocoder_t *geocoder_new(const char *ini_path);
void geocoder_free(geocoder_t *handle);

geocode_result_t geocoder_lookup(
    geocoder_t *handle,
    double lat,
    double lon,
    const char *api_name,
    const char *local_lang_override);

void geocoder_result_free(geocode_result_t *res);
```

- `geocoder_new` loads the INI, registers all adapters and returns `NULL` on
  error (the error is printed to stderr).
- `geocoder_lookup` calls `reverse_geocode_json`.
- `geocoder_result_free` releases the four strings and sets them to `NULL`.
  It does not free the struct itself.
- `geocoder_free` releases the handle.

## Example

```c
#include <regeocode/re_geocode_c_api.h>
#include <stdio.h>

int main(void) {
    geocoder_t *g = geocoder_new("re-geocode.ini");
    if (!g) return 1;

    geocode_result_t r = geocoder_lookup(g, 48.137154, 11.576124,
                                         "nominatim", "de");
    if (r.success) {
        printf("EN:    %s\n", r.address_english ? r.address_english : "");
        printf("Local: %s\n", r.address_local ? r.address_local : "");
        printf("JSON:  %s\n", r.json_full ? r.json_full : "");
    }

    geocoder_result_free(&r);
    geocoder_free(g);
    return 0;
}
```

Compile (Linux example):

```bash
cc example.c -Iinclude -Ltarget/release -lregeocode -o example
LD_LIBRARY_PATH=target/release ./example
```

On macOS use `DYLD_LIBRARY_PATH=target/release`.

A Python `ctypes` example is available at
[`examples/python_capi.py`](../examples/python_capi.py).

## Country data

The C API has no separate country-code argument. For the local `country`
adapter, set a default in the section:

```ini
[country]
Adapter = country
API-Key = DE
type = info
```

Then `geocoder_lookup(handle, lat, lon, "country", "de")` returns the bundled
country data. `country_info` is a no-op dummy and returns an empty result.

## Thread safety

A `geocoder_t` wraps `ReverseGeocoder`, whose quota manager is mutex-protected.
The API itself does not provide a higher-level synchronization guarantee;
create one handle per thread or synchronize calls externally.
