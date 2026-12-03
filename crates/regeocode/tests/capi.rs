//! Tests for the C ABI (null handling, error results and freeing).

use std::ffi::CString;
use std::ptr;

use regeocode::capi::{
    geocode_result_t, geocoder_free, geocoder_lookup, geocoder_new, geocoder_result_free,
};

#[test]
fn null_and_missing_config_are_handled() {
    unsafe {
        assert!(geocoder_new(ptr::null()).is_null());

        let missing = CString::new("/definitely/not/here/re-geocode.ini").unwrap();
        assert!(geocoder_new(missing.as_ptr()).is_null());
    }
}

#[test]
fn lookup_unknown_api_returns_error_result() {
    let directory = tempfile::tempdir().unwrap();
    let ini_path = directory.path().join("re-geocode.ini");
    std::fs::write(
        &ini_path,
        "[config]\nquota-file = quota.json\ntype = config\n",
    )
    .unwrap();

    let path = CString::new(ini_path.to_str().unwrap()).unwrap();

    unsafe {
        let handle = geocoder_new(path.as_ptr());
        assert!(!handle.is_null());

        let api = CString::new("missing").unwrap();
        let mut result = geocoder_lookup(handle, 1.0, 2.0, api.as_ptr(), ptr::null());

        assert_eq!(result.success, 0);
        assert!(result.address_english.is_null());
        assert!(result.address_local.is_null());
        assert!(result.country_code.is_null());
        assert!(result.json_full.is_null());

        geocoder_result_free(&mut result);
        geocoder_free(handle);
    }
}

#[test]
fn freeing_empty_or_null_result_is_safe() {
    unsafe {
        let mut result = geocode_result_t {
            address_english: ptr::null_mut(),
            address_local: ptr::null_mut(),
            country_code: ptr::null_mut(),
            json_full: ptr::null_mut(),
            success: 0,
        };

        geocoder_result_free(&mut result);
        geocoder_result_free(ptr::null_mut());
    }
}
