//! No-op adapter for the retired RestCountries API.
//!
//! The public API is paid/discontinued. This adapter keeps the
//! `country_info` name working without any network request and always returns
//! an empty result. Use the `country` adapter for the bundled country data.

use super::{Adapter, AddressResult};
use crate::error::Result;

/// Dummy adapter that always returns an empty result.
pub struct CountryInfoAdapter;

impl Adapter for CountryInfoAdapter {
    fn name(&self) -> &str {
        "country_info"
    }

    fn parse_response(&self, _response_body: &str) -> Result<AddressResult> {
        Ok(AddressResult::default())
    }
}
