//! Core HTTP client implementation for OpenAI API

use crate::api::base::config::ClientConfig;
use crate::api::base::options::{ClientOptions, HttpClientBuilder};
use crate::error::{OpenAIError, Result};
use reqwest::header::{AUTHORIZATION, CONTENT_TYPE, HeaderMap, HeaderValue};

/// Common HTTP client for all OpenAI API operations
#[derive(Debug, Clone)]
pub struct HttpClient {
    /// The underlying reqwest HTTP client
    client: reqwest::Client,
    /// Client configuration
    config: ClientConfig,
    /// Retries, timeouts and extra headers
    options: ClientOptions,
}

impl HttpClient {
    /// Create a new HTTP client with the given API key
    pub fn new<S: Into<String>>(api_key: S) -> Result<Self> {
        Self::builder(api_key).build()
    }

    /// Create a new HTTP client with custom base URL
    pub fn new_with_base_url<S: Into<String>>(api_key: S, base_url: S) -> Result<Self> {
        Self::builder(api_key).base_url(base_url).build()
    }

    /// Start building a client with retries, timeouts, extra headers or your own transport
    pub fn builder(api_key: impl Into<String>) -> HttpClientBuilder {
        HttpClientBuilder::new(api_key)
    }

    /// Assemble a client from validated parts
    pub(super) const fn from_parts(
        client: reqwest::Client,
        config: ClientConfig,
        options: ClientOptions,
    ) -> Self {
        Self {
            client,
            config,
            options,
        }
    }

    /// Get the request settings
    pub(super) const fn options(&self) -> &ClientOptions {
        &self.options
    }

    /// Get the API key
    #[must_use]
    pub fn api_key(&self) -> &str {
        self.config.api_key()
    }

    /// Get the base URL
    #[must_use]
    pub fn base_url(&self) -> &str {
        self.config.base_url()
    }

    /// Get the underlying reqwest client
    #[must_use]
    pub const fn client(&self) -> &reqwest::Client {
        &self.client
    }

    /// Build authorization header value
    pub(super) fn build_auth_header(&self) -> Result<HeaderValue> {
        let mut value = match &self.options.token_provider {
            Some(provider) => HeaderValue::from_str(&format!("Bearer {}", provider()?)),
            None => HeaderValue::from_str(&format!("Bearer {}", self.config.api_key())),
        }
        .map_err(crate::invalid_request_err!("Invalid API key format: {}"))?;
        value.set_sensitive(true);
        Ok(value)
    }

    /// Build standard headers for API requests
    pub fn build_headers(&self) -> Result<HeaderMap> {
        let mut headers = self.build_auth_headers()?;
        headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
        Ok(headers)
    }

    /// Build headers without Content-Type (for multipart requests)
    pub fn build_auth_headers(&self) -> Result<HeaderMap> {
        self.headers_with(&HeaderMap::new())
    }

    /// The client's headers, with those of one request in their place.
    ///
    /// A request with an `Authorization` header of its own doesn't need the client's
    /// credentials, so the token provider isn't asked for them.
    pub(crate) fn headers_with(&self, own: &HeaderMap) -> Result<HeaderMap> {
        let mut headers = self.options.headers.clone();
        if !own.contains_key(AUTHORIZATION) {
            headers.insert(AUTHORIZATION, self.build_auth_header()?);
        }
        headers.extend(own.clone());
        Ok(headers)
    }

    /// Build headers with additional OpenAI-Beta header for assistant APIs
    pub fn build_headers_with_beta(&self) -> Result<HeaderMap> {
        let mut headers = self.build_headers()?;
        headers.insert("OpenAI-Beta", HeaderValue::from_static("assistants=v2"));
        Ok(headers)
    }

    /// Build a URL from the base URL and path
    pub fn build_simple_url(&self, path: &str) -> String {
        format!("{}{}", self.config.base_url(), path)
    }

    /// Build URL with path and optional query parameters
    #[must_use]
    pub fn build_url(&self, path: &str, query_params: &[(String, String)]) -> String {
        let mut url = format!("{}{}", self.config.base_url(), path);

        if !query_params.is_empty() {
            url.push('?');
            let query_string = url::form_urlencoded::Serializer::new(String::new())
                .extend_pairs(
                    query_params
                        .iter()
                        .map(|(key, value)| (key.as_str(), value.as_str())),
                )
                .finish();
            url.push_str(&query_string);
        }

        url
    }
}
