/**
 * SPDX-FileComment: C API header for the Rust re-geocode port.
 * SPDX-FileType: SOURCE
 * SPDX-FileContributor: ZHENG Robert
 * SPDX-FileCopyrightText: 2026 ZHENG Robert
 * SPDX-License-Identifier: MIT
 *
 * @file re_geocode_c_api.h
 * @brief C ABI for the regeocode library (compatible with the C++ version).
 */

#pragma once

#ifdef __cplusplus
extern "C" {
#endif

typedef struct geocoder_t geocoder_t;

// Result struct for C
typedef struct {
  char *address_english; // Title / place
  char *address_local;   // Summary / description
  char *country_code;

  // Full JSON output as a string. Gives C users access to all attributes,
  // weather data, etc.
  char *json_full;

  int success; // 1 = ok, 0 = error
} geocode_result_t;

// Constructor / destructor
geocoder_t *geocoder_new(const char *ini_path);
void geocoder_free(geocoder_t *handle);

// Lookup
geocode_result_t geocoder_lookup(geocoder_t *handle, double lat, double lon,
                                 const char *api_name,
                                 const char *local_lang_override);

// Release the result
void geocoder_result_free(geocode_result_t *res);

#ifdef __cplusplus
}
#endif
