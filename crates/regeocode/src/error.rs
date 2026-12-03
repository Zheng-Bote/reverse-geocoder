//! Error types for the `regeocode` library.

use std::path::PathBuf;

use thiserror::Error;

/// Errors returned by the library.
#[derive(Debug, Error)]
pub enum Error {
    /// The configured INI file does not exist or cannot be read.
    #[error("INI file not found: {0}")]
    ConfigNotFound(PathBuf),

    /// An API section is missing its `URI` key.
    #[error("Missing URI in API section: {0}")]
    MissingUri(String),

    /// An API section is missing its `API-Key` key.
    #[error("Missing API-Key in API section: {0}")]
    MissingApiKey(String),

    /// The requested API is not part of the configuration.
    #[error("Unknown API: {0}")]
    UnknownApi(String),

    /// No adapter is registered under the configured adapter name.
    #[error("No adapter registered for: {0}")]
    UnknownAdapter(String),

    /// The daily quota for an API has been exhausted.
    #[error("Daily limit exceeded for API: {0}")]
    QuotaExceeded(String),

    /// The HTTP response had a non-2xx status code.
    #[error("HTTP error: {0}")]
    HttpStatus(u16),

    /// Rendering the URI template failed.
    #[error("template error: {0}")]
    Template(String),

    /// Parsing the provider response failed.
    #[error("parse error: {0}")]
    Parse(String),

    /// An I/O operation failed.
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    /// A JSON operation failed.
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),

    /// The configuration is invalid.
    #[error("configuration error: {0}")]
    Config(String),
}

/// Convenience alias for `Result<T, Error>`.
pub type Result<T> = std::result::Result<T, Error>;
