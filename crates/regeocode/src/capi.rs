//! C API compatible with the original `re_geocode_c_api.h`.
//!
//! The functions are exported from the `cdylib` target, which Cargo builds as
//! `libregeocode.dylib` (macOS) or `libregeocode.so` (Linux). The struct
//! layout and semantics match the C++ implementation, including returning
//! `NULL` for empty strings and `success = 0` on errors.

use std::ffi::{c_char, CStr, CString};
use std::ptr;

use crate::adapter::{
    Adapter, BingAdapter, CountryInfoAdapter, GeoNamesTimezoneAdapter, GeoNamesWikipediaAdapter,
    GoogleAdapter, MareaTidesAdapter, NominatimAdapter, OpenCageAdapter, OpenWeatherAdapter,
    PollutionAdapter, SeaWeatherAdapter, TidesAdapter,
};
use crate::{ConfigLoader, Coordinates, ReqwestHttpClient, ReverseGeocoder};

/// Opaque handle returned by [`geocoder_new`].
#[allow(non_camel_case_types)]
pub struct geocoder_t {
    impl_: ReverseGeocoder,
}

/// Result struct shared with C callers.
#[repr(C)]
#[allow(non_camel_case_types)]
pub struct geocode_result_t {
    /// Address/title (English).
    pub address_english: *mut c_char,
    /// Address/summary (local language).
    pub address_local: *mut c_char,
    /// ISO 3166-1 country code.
    pub country_code: *mut c_char,
    /// Full JSON response as a string.
    pub json_full: *mut c_char,
    /// `1` on success, `0` on error.
    pub success: i32,
}

fn str_dup(value: &str) -> *mut c_char {
    if value.is_empty() {
        return ptr::null_mut();
    }
    match CString::new(value) {
        Ok(text) => text.into_raw(),
        Err(_) => ptr::null_mut(),
    }
}

fn cstr_to_string(value: *const c_char) -> Option<String> {
    if value.is_null() {
        return None;
    }
    // Safety: caller guarantees a valid NUL-terminated string.
    unsafe { CStr::from_ptr(value) }
        .to_str()
        .ok()
        .map(str::to_string)
}

fn all_adapters() -> Vec<Box<dyn Adapter>> {
    vec![
        Box::new(NominatimAdapter),
        Box::new(GoogleAdapter),
        Box::new(OpenCageAdapter),
        Box::new(BingAdapter),
        Box::new(CountryInfoAdapter),
        Box::new(GeoNamesTimezoneAdapter),
        Box::new(GeoNamesWikipediaAdapter),
        Box::new(OpenWeatherAdapter),
        Box::new(PollutionAdapter),
        Box::new(MareaTidesAdapter),
        Box::new(TidesAdapter),
        Box::new(SeaWeatherAdapter),
    ]
}

/// Creates a new geocoder from an INI file.
///
/// # Safety
///
/// `ini_path` must be `NULL` or a valid NUL-terminated C string. The returned
/// handle must be released with [`geocoder_free`].
#[no_mangle]
pub unsafe extern "C" fn geocoder_new(ini_path: *const c_char) -> *mut geocoder_t {
    let Some(path) = cstr_to_string(ini_path) else {
        return ptr::null_mut();
    };

    let configuration = match ConfigLoader::new(&path).load() {
        Ok(configuration) => configuration,
        Err(error) => {
            eprintln!("C-API Init Error: {error}");
            return ptr::null_mut();
        }
    };

    let geocoder = ReverseGeocoder::new(
        configuration.apis,
        all_adapters(),
        Box::new(ReqwestHttpClient::new()),
        configuration.quota_file_path,
    );

    Box::into_raw(Box::new(geocoder_t { impl_: geocoder }))
}

/// Frees a geocoder handle.
///
/// # Safety
///
/// `handle` must be `NULL` or a pointer returned by [`geocoder_new`] that has
/// not been freed before.
#[no_mangle]
pub unsafe extern "C" fn geocoder_free(handle: *mut geocoder_t) {
    if !handle.is_null() {
        drop(Box::from_raw(handle));
    }
}

/// Performs a reverse geocoding lookup.
///
/// # Safety
///
/// `handle` must be a valid pointer returned by [`geocoder_new`]. `api_name`
/// and `local_lang_override` must be `NULL` or valid NUL-terminated C strings.
/// The returned result must be released with [`geocoder_result_free`].
#[no_mangle]
pub unsafe extern "C" fn geocoder_lookup(
    handle: *mut geocoder_t,
    lat: f64,
    lon: f64,
    api_name: *const c_char,
    local_lang_override: *const c_char,
) -> geocode_result_t {
    let mut result = geocode_result_t {
        address_english: ptr::null_mut(),
        address_local: ptr::null_mut(),
        country_code: ptr::null_mut(),
        json_full: ptr::null_mut(),
        success: 0,
    };

    if handle.is_null() {
        return result;
    }

    let Some(api_name) = cstr_to_string(api_name) else {
        return result;
    };
    let language = cstr_to_string(local_lang_override).unwrap_or_default();

    let geocoder = &(*handle).impl_;
    let json =
        match geocoder.reverse_geocode_json(&Coordinates::new(lat, lon), &api_name, &language) {
            Ok(json) => json,
            Err(_) => return result,
        };

    result.json_full = str_dup(&json.to_string());

    if let Some(payload) = json.get("result") {
        let english = payload
            .get("address_english")
            .and_then(|value| value.as_str())
            .or_else(|| payload.get("title").and_then(|value| value.as_str()))
            .unwrap_or("");
        let local = payload
            .get("address_local")
            .and_then(|value| value.as_str())
            .or_else(|| payload.get("summary").and_then(|value| value.as_str()))
            .unwrap_or("");
        let country_code = payload
            .get("country_code")
            .and_then(|value| value.as_str())
            .unwrap_or("");

        result.address_english = str_dup(english);
        result.address_local = str_dup(local);
        result.country_code = str_dup(country_code);
    }

    result.success = 1;
    result
}

/// Releases the strings owned by a [`geocode_result_t`].
///
/// # Safety
///
/// `res` must be `NULL` or point to a result returned by [`geocoder_lookup`]
/// that has not been freed before. The struct itself is not deallocated.
#[no_mangle]
pub unsafe extern "C" fn geocoder_result_free(res: *mut geocode_result_t) {
    if res.is_null() {
        return;
    }

    let result = &mut *res;
    let fields = [
        &mut result.address_english,
        &mut result.address_local,
        &mut result.country_code,
        &mut result.json_full,
    ];

    for field in fields {
        if !(*field).is_null() {
            drop(CString::from_raw(*field));
            *field = ptr::null_mut();
        }
    }
}
