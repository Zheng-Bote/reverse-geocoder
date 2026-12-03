//! HTTP client abstraction.
//!
//! The core only depends on the [`HttpClient`] trait, which keeps the library
//! testable without network access. The default implementation uses
//! `reqwest` in blocking mode and mirrors the behaviour of the original C++
//! `libcurl` wrapper: transport failures are reported as status code `599`
//! instead of an error.

use std::time::Duration;

use crate::error::{Error, Result};

/// A minimal HTTP response.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HttpResponse {
    /// HTTP status code. `599` signals a transport/network error.
    pub status_code: u16,
    /// Response body.
    pub body: String,
}

/// Abstraction over an HTTP GET client.
pub trait HttpClient: Send + Sync {
    /// Performs a GET request with the given timeout.
    ///
    /// A zero timeout means "no timeout" (matching `CURLOPT_TIMEOUT = 0`).
    fn get(&self, url: &str, timeout: Duration) -> Result<HttpResponse>;

    /// Performs a GET request with additional headers.
    ///
    /// The default implementation ignores the headers; clients that support
    /// them (like [`ReqwestHttpClient`]) override this method.
    fn get_with_headers(
        &self,
        url: &str,
        timeout: Duration,
        headers: &[(String, String)],
    ) -> Result<HttpResponse> {
        let _ = headers;
        self.get(url, timeout)
    }
}

/// Blocking `reqwest` based HTTP client.
#[derive(Debug, Clone)]
pub struct ReqwestHttpClient {
    client: reqwest::blocking::Client,
}

impl ReqwestHttpClient {
    /// Creates a new client with the library's user agent.
    pub fn new() -> Self {
        let client = reqwest::blocking::Client::builder()
            .user_agent("regeocode-rust/1.0")
            .build()
            .expect("failed to build reqwest client");
        Self { client }
    }
}

impl Default for ReqwestHttpClient {
    fn default() -> Self {
        Self::new()
    }
}

impl HttpClient for ReqwestHttpClient {
    fn get(&self, url: &str, timeout: Duration) -> Result<HttpResponse> {
        self.get_with_headers(url, timeout, &[])
    }

    fn get_with_headers(
        &self,
        url: &str,
        timeout: Duration,
        headers: &[(String, String)],
    ) -> Result<HttpResponse> {
        let mut request = self.client.get(url);
        if !timeout.is_zero() {
            request = request.timeout(timeout);
        }

        for (name, value) in headers {
            let header_name = reqwest::header::HeaderName::try_from(name.as_str())
                .map_err(|error| Error::Config(format!("invalid header name '{name}': {error}")))?;
            let header_value =
                reqwest::header::HeaderValue::try_from(value.as_str()).map_err(|error| {
                    Error::Config(format!("invalid header value for '{name}': {error}"))
                })?;
            request = request.header(header_name, header_value);
        }

        match request.send() {
            Ok(response) => {
                let status_code = response.status().as_u16();
                let body = response.text().unwrap_or_default();
                Ok(HttpResponse { status_code, body })
            }
            Err(error) => Ok(HttpResponse {
                status_code: 599,
                body: error.to_string(),
            }),
        }
    }
}
