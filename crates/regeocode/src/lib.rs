//! `regeocode` — a Rust port of the `re-geocode` reverse geocoding library.
//!
//! The crate unifies multiple reverse geocoding providers behind a single
//! facade with fallback strategies, daily quota management, dual-language
//! lookups and parallel batch processing.

pub mod adapter;
pub mod capi;
pub mod config;
pub mod core;
pub mod error;
pub mod geonames;
pub mod http;
pub mod quota;

pub use adapter::{
    Adapter, AddressResult, BingAdapter, CountryAdapter, CountryInfoAdapter,
    GeoNamesTimezoneAdapter, GeoNamesWikipediaAdapter, GoogleAdapter, MareaTidesAdapter,
    NominatimAdapter, OpenCageAdapter, OpenWeatherAdapter, PollutionAdapter, SeaWeatherAdapter,
    TidesAdapter,
};
pub use config::{ApiConfig, ConfigLoader, Configuration};
pub use core::{Coordinates, ReverseGeocoder};
pub use error::{Error, Result};
pub use http::{HttpClient, HttpResponse, ReqwestHttpClient};
pub use quota::QuotaManager;
