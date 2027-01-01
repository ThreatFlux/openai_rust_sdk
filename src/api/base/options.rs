//! Optional behavior for [`HttpClient`]: retries, timeouts,
//! organization and project headers, and a caller-supplied `reqwest::Client`.

use crate::api::base::client::HttpClient;
use crate::api::base::config::{ClientConfig, DEFAULT_BASE_URL};
use crate::error::{OpenAIError, Result};
use reqwest::header::{AUTHORIZATION, HeaderMap, HeaderName, HeaderValue, RETRY_AFTER};
use std::fmt;
use std::sync::Arc;
use std::time::Duration;

/// Supplies the bearer token for each request, so short-lived tokens can be refreshed
pub type TokenProvider = Arc<dyn Fn() -> Result<String> + Send + Sync>;

/// When and how often a failed request is sent again.
///
/// Connection failures and the statuses 408, 409, 429 and 5xx are retried,
/// unless the server answers with `x-should-retry: false`. With `x-should-retry: true`
/// any other error status is retried too, but never a successful reply. A `Retry-After`
/// or `retry-after-ms` header sets the wait; without one the wait doubles from
/// `initial_delay` up to `max_delay`, with jitter.
///
/// A timed out request may have reached the server, so a retry can repeat its effect.
/// [`ApiRequest::without_retries`](super::ApiRequest::without_retries) switches retries
/// off for one request.
///
/// Requests whose body can't be replayed are sent once. That includes every upload of a
/// file (`multipart/form-data`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RetryPolicy {
    /// How many times a request may be sent again after the first attempt
    pub max_retries: u32,
    /// Wait before the first retry when the server doesn't name one
    pub initial_delay: Duration,
    /// Longest wait the client picks for itself
    pub max_delay: Duration,
    /// Longest server-requested wait to honor. A longer one returns the error instead.
    pub max_retry_after: Duration,
}

impl RetryPolicy {
    /// Never retry. This is the default.
    #[must_use]
    pub const fn none() -> Self {
        Self::with_max_retries(0)
    }

    /// Retry up to `max_retries` times with the standard delays
    #[must_use]
    pub const fn with_max_retries(max_retries: u32) -> Self {
        Self {
            max_retries,
            initial_delay: Duration::from_millis(500),
            max_delay: Duration::from_secs(8),
            max_retry_after: Duration::from_mins(1),
        }
    }

    /// Wait before retry number `attempt` (starting at 0), or `None` to give up
    fn delay(&self, attempt: u32, headers: Option<&HeaderMap>) -> Option<Duration> {
        if let Some(wait) = headers.and_then(retry_after) {
            return (wait <= self.max_retry_after).then_some(wait);
        }
        let factor = 2_u32.saturating_pow(attempt.min(16));
        let delay = self
            .initial_delay
            .saturating_mul(factor)
            .min(self.max_delay);
        // Up to 25% shorter, so that many clients don't retry in step.
        Some(delay.mul_f64(rand::random::<f64>().mul_add(-0.25, 1.0)))
    }

    /// Whether the response is an error that asks for, or allows, another attempt
    fn should_retry(response: &reqwest::Response) -> bool {
        let status = response.status();
        if !status.is_client_error() && !status.is_server_error() {
            return false;
        }
        match response
            .headers()
            .get("x-should-retry")
            .and_then(|value| value.to_str().ok())
        {
            Some("true") => true,
            Some("false") => false,
            _ => matches!(status.as_u16(), 408 | 409 | 429) || status.is_server_error(),
        }
    }
}

impl Default for RetryPolicy {
    fn default() -> Self {
        Self::none()
    }
}

/// Read the wait a server asked for, in milliseconds, seconds or as an HTTP date.
///
/// A value that isn't a wait, such as a negative number, is ignored.
fn retry_after(headers: &HeaderMap) -> Option<Duration> {
    let text = |name: &str| headers.get(name).and_then(|value| value.to_str().ok());
    // A wait too long for a `Duration` is still a request to wait, so it isn't ignored.
    let wait = |seconds: f64| {
        (seconds >= 0.0).then(|| Duration::try_from_secs_f64(seconds).unwrap_or(Duration::MAX))
    };
    if let Some(delay) = text("retry-after-ms")
        .and_then(|value| value.trim().parse::<f64>().ok())
        .and_then(|milliseconds| wait(milliseconds / 1000.0))
    {
        return Some(delay);
    }
    let value = text(RETRY_AFTER.as_str())?.trim();
    if let Ok(seconds) = value.parse::<f64>() {
        return wait(seconds);
    }
    let at = jiff::fmt::rfc2822::parse(value).ok()?.timestamp();
    let wait = at.duration_since(jiff::Timestamp::now());
    Some(Duration::try_from(wait).unwrap_or(Duration::ZERO))
}

/// Settings shared by every request of one [`HttpClient`]
#[derive(Clone, Default)]
pub(super) struct ClientOptions {
    /// Headers added to every request
    pub(super) headers: HeaderMap,
    /// Limit for one attempt
    pub(super) timeout: Option<Duration>,
    /// Retry behavior
    pub(super) retry: RetryPolicy,
    /// Source of the bearer token, in place of the fixed API key
    pub(super) token_provider: Option<TokenProvider>,
    /// Whether the caller supplied the `reqwest::Client`
    pub(super) custom_transport: bool,
}

impl fmt::Debug for ClientOptions {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ClientOptions")
            .field("headers", &self.headers.keys().collect::<Vec<_>>())
            .field("timeout", &self.timeout)
            .field("retry", &self.retry)
            .field("token_provider", &self.token_provider.is_some())
            .field("custom_transport", &self.custom_transport)
            .finish()
    }
}

/// Builds an [`HttpClient`] with retries, timeouts, extra headers or your own transport.
///
/// ```rust
/// use openai_rust_sdk::api::base::{HttpClient, RetryPolicy};
/// use openai_rust_sdk::api::common::ApiClientConstructors;
/// use openai_rust_sdk::api::responses_v2::ResponsesApiV2;
/// use std::time::Duration;
///
/// # fn main() -> openai_rust_sdk::Result<()> {
/// let http = HttpClient::builder("your-api-key")
///     .organization("org_123")
///     .project("proj_456")
///     .timeout(Duration::from_secs(60))
///     .retry(RetryPolicy::with_max_retries(2))
///     .build()?;
/// let responses = ResponsesApiV2::from_http_client(http);
/// # let _ = responses;
/// # Ok(())
/// # }
/// ```
#[derive(Clone)]
pub struct HttpClientBuilder {
    /// Fixed API key
    api_key: String,
    /// Base URL
    base_url: String,
    /// Transport to use in place of a new one
    client: Option<reqwest::Client>,
    /// Headers still to be validated
    headers: Vec<(String, String)>,
    /// Remaining settings
    options: ClientOptions,
}

impl fmt::Debug for HttpClientBuilder {
    /// Leaves out the API key and header values, so that they don't end up in logs
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HttpClientBuilder")
            .field("base_url", &self.base_url)
            .finish_non_exhaustive()
    }
}

impl HttpClientBuilder {
    /// Start from an API key
    pub(super) fn new(api_key: impl Into<String>) -> Self {
        Self {
            api_key: api_key.into(),
            base_url: DEFAULT_BASE_URL.to_string(),
            client: None,
            headers: Vec::new(),
            options: ClientOptions::default(),
        }
    }

    /// Send requests to another base URL
    #[must_use]
    pub fn base_url(mut self, base_url: impl Into<String>) -> Self {
        self.base_url = base_url.into();
        self
    }

    /// Bill requests to this organization (`OpenAI-Organization`)
    #[must_use]
    pub fn organization(self, organization: impl Into<String>) -> Self {
        self.header("OpenAI-Organization", organization)
    }

    /// Bill requests to this project (`OpenAI-Project`)
    #[must_use]
    pub fn project(self, project: impl Into<String>) -> Self {
        self.header("OpenAI-Project", project)
    }

    /// Add a header to every request.
    ///
    /// [`build`](Self::build) refuses `Authorization`, which comes from the API key or the
    /// [`token_provider`](Self::token_provider).
    #[must_use]
    pub fn header(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.headers.push((name.into(), value.into()));
        self
    }

    /// Limit how long one attempt may take.
    ///
    /// For a streamed reply the limit covers the wait until the reply starts,
    /// not the stream itself.
    #[must_use]
    pub const fn timeout(mut self, timeout: Duration) -> Self {
        self.options.timeout = Some(timeout);
        self
    }

    /// Choose when failed requests are sent again
    #[must_use]
    pub const fn retry(mut self, retry: RetryPolicy) -> Self {
        self.options.retry = retry;
        self
    }

    /// Use your own `reqwest::Client`, for example with a proxy or a client certificate
    #[must_use]
    pub fn http_client(mut self, client: reqwest::Client) -> Self {
        self.client = Some(client);
        self
    }

    /// Ask for the bearer token before every attempt.
    ///
    /// Use this for short-lived tokens, such as workload identity federation.
    /// The fixed API key is then only what [`HttpClient::api_key`] returns.
    #[must_use]
    pub fn token_provider(
        mut self,
        provider: impl Fn() -> Result<String> + Send + Sync + 'static,
    ) -> Self {
        self.options.token_provider = Some(Arc::new(provider));
        self
    }

    /// Build the client
    ///
    /// # Errors
    ///
    /// Returns an error if the API key is empty, or a header is malformed or `Authorization`.
    pub fn build(mut self) -> Result<HttpClient> {
        let config = ClientConfig::new_with_base_url(self.api_key, self.base_url)?;
        for (name, value) in self.headers {
            let header = HeaderName::try_from(name.as_str())
                .map_err(crate::invalid_request_err!("Invalid header name: {}"))?;
            let value = HeaderValue::from_str(&value)
                .map_err(crate::invalid_request_err!("Invalid header value: {}"))?;
            if header == AUTHORIZATION {
                return Err(OpenAIError::invalid_request(
                    "The Authorization header comes from the API key or the token provider",
                ));
            }
            self.options.headers.insert(header, value);
        }
        self.options.custom_transport = self.client.is_some();
        Ok(HttpClient::from_parts(
            self.client.unwrap_or_default(),
            config,
            self.options,
        ))
    }
}

/// Whether a request error happened before the server can have answered
fn is_transient(error: &reqwest::Error) -> bool {
    error.is_connect() || error.is_timeout()
}

/// How one request is sent
#[derive(Debug, Clone, Copy)]
pub(crate) struct Delivery {
    /// The reply is read as a stream, so the timeout ends with its headers
    pub(crate) streaming: bool,
    /// Follow the client's retry policy
    pub(crate) retry: bool,
    /// Ask the token provider for a new token before a retry. Only for requests whose
    /// `Authorization` header came from this client.
    pub(crate) refresh_token: bool,
}

impl Delivery {
    /// How to send a request that carries this client's own credentials
    fn managed() -> Self {
        Self::with_headers(&HeaderMap::new())
    }

    /// How to send a request with this client's credentials and headers of the
    /// caller's own.
    /// An `Authorization` header among them isn't replaced before a retry.
    pub(crate) fn with_headers(headers: &HeaderMap) -> Self {
        Self {
            refresh_token: !headers.contains_key(AUTHORIZATION),
            ..Self::default()
        }
    }
}

impl Default for Delivery {
    fn default() -> Self {
        Self {
            streaming: false,
            retry: true,
            refresh_token: false,
        }
    }
}

impl HttpClient {
    /// Send a request with this client's timeout and retry policy.
    ///
    /// The response is returned whatever its status is. A retry repeats the request as you
    /// built it, with or without an `Authorization` header. Use [`request`](Self::request)
    /// for requests that a token provider signs anew before each attempt.
    ///
    /// # Errors
    ///
    /// Returns [`OpenAIError::Timeout`] when the configured timeout runs out,
    /// and [`OpenAIError::Request`] for other transport failures.
    pub async fn send(&self, request: reqwest::RequestBuilder) -> Result<reqwest::Response> {
        self.send_with(request, Delivery::default()).await
    }

    /// Send a request that carries this client's own credentials
    pub(crate) async fn send_managed(
        &self,
        request: reqwest::RequestBuilder,
    ) -> Result<reqwest::Response> {
        self.send_with(request, Delivery::managed()).await
    }

    /// Like [`Self::send_managed`], but once, whatever the retry policy is, because
    /// repeating the request does harm
    pub(crate) async fn send_once(
        &self,
        request: reqwest::RequestBuilder,
    ) -> Result<reqwest::Response> {
        let delivery = Delivery {
            retry: false,
            ..Delivery::managed()
        };
        self.send_with(request, delivery).await
    }

    /// Whether requests go through a `reqwest::Client` that the caller supplied
    pub(crate) const fn has_custom_transport(&self) -> bool {
        self.options().custom_transport
    }

    /// Like [`Self::send_managed`], for a reply that is read as a stream
    pub(crate) async fn send_streaming(
        &self,
        request: reqwest::RequestBuilder,
    ) -> Result<reqwest::Response> {
        let delivery = Delivery {
            streaming: true,
            ..Delivery::managed()
        };
        self.send_with(request, delivery).await
    }

    /// Send a request, retrying as the policy allows
    pub(crate) async fn send_with(
        &self,
        request: reqwest::RequestBuilder,
        delivery: Delivery,
    ) -> Result<reqwest::Response> {
        let policy = &self.options().retry;
        let mut next = request;
        let mut attempt = 0;
        loop {
            let replay = if delivery.retry && attempt < policy.max_retries {
                next.try_clone()
            } else {
                None
            };
            let outcome = self.attempt(next, delivery.streaming).await;
            let Some(replay) = replay else {
                return outcome;
            };
            let delay = match &outcome {
                Ok(response) if RetryPolicy::should_retry(response) => {
                    policy.delay(attempt, Some(response.headers()))
                }
                Err(OpenAIError::Timeout(_)) => policy.delay(attempt, None),
                Err(OpenAIError::Request(error)) if is_transient(error) => {
                    policy.delay(attempt, None)
                }
                _ => None,
            };
            let Some(delay) = delay else {
                return outcome;
            };
            tokio::time::sleep(delay).await;
            next = if delivery.refresh_token {
                self.refresh_token(replay)?
            } else {
                replay
            };
            attempt += 1;
        }
    }

    /// Send a request once, within the configured timeout
    async fn attempt(
        &self,
        request: reqwest::RequestBuilder,
        streaming: bool,
    ) -> Result<reqwest::Response> {
        let Some(limit) = self.options().timeout else {
            return Ok(request.send().await?);
        };
        let timed_out = || OpenAIError::Timeout(format!("no reply within {limit:?}"));
        if streaming {
            return match tokio::time::timeout(limit, request.send()).await {
                Ok(response) => Ok(response?),
                Err(_) => Err(timed_out()),
            };
        }
        request.timeout(limit).send().await.map_err(|error| {
            if error.is_timeout() {
                timed_out()
            } else {
                error.into()
            }
        })
    }

    /// Replace the bearer token on a request that is about to be sent again.
    /// Every other header stays as it was first sent.
    fn refresh_token(&self, request: reqwest::RequestBuilder) -> Result<reqwest::RequestBuilder> {
        if self.options().token_provider.is_none() {
            return Ok(request);
        }
        let token = HeaderMap::from_iter([(AUTHORIZATION, self.build_auth_header()?)]);
        Ok(request.headers(token))
    }
}
