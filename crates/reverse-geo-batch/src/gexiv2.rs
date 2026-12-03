//! Minimal safe wrapper around the gexiv2 C API.
//!
//! `rexiv2` 0.10 only supports the pre-0.15 ABI (it calls the removed
//! `gexiv2_metadata_free` and passes too few arguments on newer releases), so
//! we bind the handful of functions we need directly. The build script selects
//! the ABI variant based on the gexiv2 version reported by pkg-config:
//!
//! * gexiv2 < 0.15: `gexiv2_metadata_free`, no `GError` on tag accessors.
//! * gexiv2 >= 0.15: `GObject` lifetime, `GError**` on tag accessors.

use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::path::Path;
use std::ptr;

#[repr(C)]
struct GError {
    domain: u32,
    code: i32,
    message: *mut c_char,
}

/// Opaque `GExiv2Metadata` handle.
type GExiv2Metadata = c_void;

extern "C" {
    fn gexiv2_initialize() -> c_int;
    fn gexiv2_metadata_new() -> *mut GExiv2Metadata;
    fn gexiv2_metadata_open_path(
        metadata: *mut GExiv2Metadata,
        path: *const c_char,
        error: *mut *mut GError,
    ) -> c_int;
    fn gexiv2_metadata_save_file(
        metadata: *mut GExiv2Metadata,
        path: *const c_char,
        error: *mut *mut GError,
    ) -> c_int;
    fn g_free(memory: *mut c_void);
    fn g_error_free(error: *mut GError);
}

#[cfg(gexiv2_015)]
mod abi {
    use super::*;

    extern "C" {
        fn gexiv2_metadata_has_tag(
            metadata: *mut GExiv2Metadata,
            tag: *const c_char,
            error: *mut *mut GError,
        ) -> c_int;
        fn gexiv2_metadata_get_tag_string(
            metadata: *mut GExiv2Metadata,
            tag: *const c_char,
            error: *mut *mut GError,
        ) -> *mut c_char;
        fn gexiv2_metadata_set_tag_string(
            metadata: *mut GExiv2Metadata,
            tag: *const c_char,
            value: *const c_char,
            error: *mut *mut GError,
        ) -> c_int;
        fn gexiv2_metadata_clear_tag(
            metadata: *mut GExiv2Metadata,
            tag: *const c_char,
            error: *mut *mut GError,
        ) -> c_int;
        fn g_object_unref(object: *mut c_void);
    }

    pub unsafe fn has_tag(
        metadata: *mut GExiv2Metadata,
        tag: *const c_char,
    ) -> (c_int, *mut GError) {
        let mut error = ptr::null_mut();
        let result = gexiv2_metadata_has_tag(metadata, tag, &mut error);
        (result, error)
    }

    pub unsafe fn get_tag_string(
        metadata: *mut GExiv2Metadata,
        tag: *const c_char,
    ) -> (*mut c_char, *mut GError) {
        let mut error = ptr::null_mut();
        let result = gexiv2_metadata_get_tag_string(metadata, tag, &mut error);
        (result, error)
    }

    pub unsafe fn set_tag_string(
        metadata: *mut GExiv2Metadata,
        tag: *const c_char,
        value: *const c_char,
    ) -> (c_int, *mut GError) {
        let mut error = ptr::null_mut();
        let result = gexiv2_metadata_set_tag_string(metadata, tag, value, &mut error);
        (result, error)
    }

    pub unsafe fn clear_tag(
        metadata: *mut GExiv2Metadata,
        tag: *const c_char,
    ) -> (c_int, *mut GError) {
        let mut error = ptr::null_mut();
        let result = gexiv2_metadata_clear_tag(metadata, tag, &mut error);
        (result, error)
    }

    pub unsafe fn free_metadata(metadata: *mut GExiv2Metadata) {
        g_object_unref(metadata);
    }
}

#[cfg(not(gexiv2_015))]
mod abi {
    use super::*;

    extern "C" {
        fn gexiv2_metadata_has_tag(metadata: *mut GExiv2Metadata, tag: *const c_char) -> c_int;
        fn gexiv2_metadata_get_tag_string(
            metadata: *mut GExiv2Metadata,
            tag: *const c_char,
        ) -> *mut c_char;
        fn gexiv2_metadata_set_tag_string(
            metadata: *mut GExiv2Metadata,
            tag: *const c_char,
            value: *const c_char,
        ) -> c_int;
        fn gexiv2_metadata_clear_tag(metadata: *mut GExiv2Metadata, tag: *const c_char) -> c_int;
        fn gexiv2_metadata_free(metadata: *mut GExiv2Metadata);
    }

    pub unsafe fn has_tag(
        metadata: *mut GExiv2Metadata,
        tag: *const c_char,
    ) -> (c_int, *mut GError) {
        (gexiv2_metadata_has_tag(metadata, tag), ptr::null_mut())
    }

    pub unsafe fn get_tag_string(
        metadata: *mut GExiv2Metadata,
        tag: *const c_char,
    ) -> (*mut c_char, *mut GError) {
        (
            gexiv2_metadata_get_tag_string(metadata, tag),
            ptr::null_mut(),
        )
    }

    pub unsafe fn set_tag_string(
        metadata: *mut GExiv2Metadata,
        tag: *const c_char,
        value: *const c_char,
    ) -> (c_int, *mut GError) {
        (
            gexiv2_metadata_set_tag_string(metadata, tag, value),
            ptr::null_mut(),
        )
    }

    pub unsafe fn clear_tag(
        metadata: *mut GExiv2Metadata,
        tag: *const c_char,
    ) -> (c_int, *mut GError) {
        (gexiv2_metadata_clear_tag(metadata, tag), ptr::null_mut())
    }

    pub unsafe fn free_metadata(metadata: *mut GExiv2Metadata) {
        gexiv2_metadata_free(metadata);
    }
}

/// Initializes gexiv2. Call once from the main thread.
pub fn initialize() -> Result<(), String> {
    if unsafe { gexiv2_initialize() } == 0 {
        Err("gexiv2_initialize failed".to_string())
    } else {
        Ok(())
    }
}

/// Metadata of an image file.
pub struct Metadata {
    raw: *mut GExiv2Metadata,
}

impl Metadata {
    /// Opens the metadata of an existing image.
    pub fn open(path: &Path) -> Result<Self, String> {
        let c_path = path_to_cstring(path)?;
        let raw = unsafe { gexiv2_metadata_new() };
        if raw.is_null() {
            return Err("gexiv2_metadata_new returned NULL".to_string());
        }

        let mut error: *mut GError = ptr::null_mut();
        let ok = unsafe { gexiv2_metadata_open_path(raw, c_path.as_ptr(), &mut error) };
        if ok == 0 {
            let message = take_error(error);
            unsafe { abi::free_metadata(raw) };
            return Err(message);
        }

        Ok(Self { raw })
    }

    /// Returns whether the image has a tag.
    pub fn has_tag(&self, tag: &str) -> bool {
        let c_tag = match CString::new(tag) {
            Ok(value) => value,
            Err(_) => return false,
        };

        let (result, error) = unsafe { abi::has_tag(self.raw, c_tag.as_ptr()) };
        if !error.is_null() {
            let _ = take_error(error);
        }
        result != 0
    }

    /// Reads a tag as a string.
    pub fn get_tag_string(&self, tag: &str) -> Result<String, String> {
        let c_tag = CString::new(tag).map_err(|_| format!("invalid tag name: {tag}"))?;

        let (value, error) = unsafe { abi::get_tag_string(self.raw, c_tag.as_ptr()) };
        if !error.is_null() {
            return Err(take_error(error));
        }
        if value.is_null() {
            return Err(format!("tag not found: {tag}"));
        }

        let text = unsafe { CStr::from_ptr(value) }
            .to_string_lossy()
            .into_owned();
        unsafe { g_free(value as *mut c_void) };
        Ok(text)
    }

    /// Writes a tag as a string.
    pub fn set_tag_string(&self, tag: &str, value: &str) -> Result<(), String> {
        let c_tag = CString::new(tag).map_err(|_| format!("invalid tag name: {tag}"))?;
        let c_value = CString::new(value).map_err(|_| format!("value contains NUL: {tag}"))?;

        let (ok, error) =
            unsafe { abi::set_tag_string(self.raw, c_tag.as_ptr(), c_value.as_ptr()) };
        if !error.is_null() {
            return Err(take_error(error));
        }
        if ok == 0 {
            return Err(format!("failed to set tag: {tag}"));
        }
        Ok(())
    }

    /// Removes a tag if it exists.
    pub fn clear_tag(&self, tag: &str) {
        let Ok(c_tag) = CString::new(tag) else {
            return;
        };
        let (_ok, error) = unsafe { abi::clear_tag(self.raw, c_tag.as_ptr()) };
        if !error.is_null() {
            let _ = take_error(error);
        }
    }

    /// Writes the modified metadata back to the file.
    pub fn save_to_file(&self, path: &Path) -> Result<(), String> {
        let c_path = path_to_cstring(path)?;
        let mut error: *mut GError = ptr::null_mut();
        let ok = unsafe { gexiv2_metadata_save_file(self.raw, c_path.as_ptr(), &mut error) };
        if ok == 0 {
            return Err(take_error(error));
        }
        if !error.is_null() {
            let _ = take_error(error);
        }
        Ok(())
    }
}

impl Drop for Metadata {
    fn drop(&mut self) {
        if !self.raw.is_null() {
            unsafe { abi::free_metadata(self.raw) };
        }
    }
}

fn path_to_cstring(path: &Path) -> Result<CString, String> {
    CString::new(path.to_string_lossy().as_bytes())
        .map_err(|_| format!("path contains NUL: {}", path.display()))
}

fn take_error(error: *mut GError) -> String {
    if error.is_null() {
        return "unknown gexiv2 error".to_string();
    }

    unsafe {
        let message = if (*error).message.is_null() {
            "unknown gexiv2 error".to_string()
        } else {
            CStr::from_ptr((*error).message)
                .to_string_lossy()
                .into_owned()
        };
        g_error_free(error);
        message
    }
}
