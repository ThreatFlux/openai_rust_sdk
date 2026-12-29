//! Requests to any endpoint, with access to the response status and headers

use crate::api::base::client::HttpClient;
use crate::api::base::options::Delivery;
use crate::error::Result;
use reqwest::Method;
use reqwest::header::{HeaderMap, HeaderName, HeaderValue};
use serde::de::DeserializeOwned;

/// A decoded reply together with its status and headers
#[derive(Debug, Clone)]
pub struct ApiResponse<T> {
    /// Decoded body
    pub data: T,
    /// HTTP status
    pub status: reqwest::StatusCode,
    /// Response headers, including the `x-ratelimit-*` family
    pub headers: HeaderMap,
}

impl<T> ApiResponse<T> {
    /// The `x-request-id` to quote when reporting a problem to OpenAI
    #[must_use]
    pub fn request_id(&self) -> Option<&str> {
        self.header("x-request-id")
    }

    /// Read one response header as text
    #[must_use]
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.get(name).and_then(|value| value.to_str().ok())
    }
}

/// A request to one API path, made by [`HttpClient::request`].
///
/// Use it for endpoints without a typed client, or to read response headers.
#[must_use = "a request does nothing until it is sent"]
pub struct ApiRequest<'a> {
    /// Client that sends the request
    client: &'a HttpClient,
    /// HTTP method
    method: Method,
    /// Path below the base URL
    path: String,
    /// Query parameters
    query: Vec<(String, String)>,
    /// Extra headers
    headers: HeaderMap,
    /// Whether the client's retry policy applies
    retry: bool,
    /// JSON body
    body: Option<serde_json::Value>,
}

impl std::fmt::Debug for ApiRequest<'_> {
    /// Leaves out header values and the body, which can hold credentials
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ApiRequest")
            .field("method", &self.method)
            .field("path", &self.path)
            .field("headers", &self.headers.keys().collect::<Vec<_>>())
            .finish_non_exhaustive()
    }
}

impl ApiRequest<'_> {
    /// Add query parameters
    pub fn query(mut self, query: impl IntoIterator<Item = (String, String)>) -> Self {
        self.query.extend(query);
        self
    }

    /// Set a header, replacing the client's own value for it
    pub fn header(mut self, name: HeaderName, value: HeaderValue) -> Self {
        self.headers.insert(name, value);
        self
    }

    /// Set the `OpenAI-Beta` header
    pub fn beta(self, value: &'static str) -> Self {
        self.header(
            HeaderName::from_static("openai-beta"),
            HeaderValue::from_static(value),
        )
    }

    /// Set the JSON body
    ///
    /// # Errors
    ///
    /// Returns an error if the body can't be serialized.
    pub fn json<B: serde::Serialize + ?Sized>(mut self, body: &B) -> Result<Self> {
        self.body = Some(serde_json::to_value(body)?);
        Ok(self)
    }

    /// Send this request once, whatever the client's retry policy is.
    ///
    /// Use it where a repeated request does harm, such as placing a phone call.
    pub const fn without_retries(mut self) -> Self {
        self.retry = false;
        self
    }

    /// How to send this request
    fn delivery(&self, streaming: bool) -> Delivery {
        Delivery {
            streaming,
            retry: self.retry,
            ..Delivery::with_headers(&self.headers)
        }
    }

    /// Turn the parts into a `reqwest` request
    fn build(self) -> Result<reqwest::RequestBuilder> {
        let url = self.client.build_url(&self.path, &self.query);
        let mut headers = self.client.build_auth_headers()?;
        for (name, value) in &self.headers {
            headers.insert(name, value.clone());
        }
        let request = self
            .client
            .client()
            .request(self.method, url)
            .headers(headers);
        Ok(match &self.body {
            Some(body) => request.json(body),
            None => request,
        })
    }

    /// Send the request and decode the JSON reply. An empty reply decodes as `null`.
    ///
    /// # Errors
    ///
    /// Returns an error if the request fails, the API answers with an error
    /// status, or the reply doesn't match `T`.
    pub async fn send<T: DeserializeOwned>(self) -> Result<ApiResponse<T>> {
        let client = self.client;
        let delivery = self.delivery(false);
        let response = client.send_with(self.build()?, delivery).await?;
        let status = response.status();
        let headers = response.headers().clone();
        let data = client.handle_response(response).await?;
        Ok(ApiResponse {
            data,
            status,
            headers,
        })
    }

    /// Send the request and read the whole reply as bytes, within the client's timeout
    pub(crate) async fn send_bytes(self) -> Result<bytes::Bytes> {
        let client = self.client;
        let delivery = self.delivery(false);
        let response = client.send_with(self.build()?, delivery).await?;
        client.read_bytes(response).await
    }

    /// Send the request and return the raw response, for streams and binary content.
    ///
    /// The client's timeout covers the wait for the headers, not reading the body.
    ///
    /// # Errors
    ///
    /// Returns an error if the request fails or the API answers with an error status.
    pub async fn send_raw(self) -> Result<reqwest::Response> {
        let client = self.client;
        let delivery = self.delivery(true);
        let response = client.send_with(self.build()?, delivery).await?;
        let status = response.status();
        if status.is_success() {
            Ok(response)
        } else {
            client.handle_error_response(response, status).await
        }
    }
}

impl HttpClient {
    /// Start a request to any path below the base URL
    ///
    /// ```rust,no_run
    /// use openai_rust_sdk::api::base::HttpClient;
    /// use reqwest::Method;
    /// use serde_json::Value;
    ///
    /// # async fn run() -> openai_rust_sdk::Result<()> {
    /// let http = HttpClient::new("your-api-key")?;
    /// let models = http.request(Method::GET, "/v1/models").send::<Value>().await?;
    /// println!("{:?}", models.request_id());
    /// # Ok(())
    /// # }
    /// ```
    pub fn request(&self, method: Method, path: impl Into<String>) -> ApiRequest<'_> {
        ApiRequest {
            client: self,
            method,
            path: path.into(),
            query: Vec::new(),
            headers: HeaderMap::new(),
            retry: true,
            body: None,
        }
    }
}
