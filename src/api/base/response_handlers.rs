//! Response handling and error conversion functionality

use crate::api::base::client::HttpClient;
use crate::error::{OpenAIError, Result};
use serde::de::DeserializeOwned;

/// Mask API keys, ephemeral keys and webhook secrets in text that goes into an error
fn redact(text: &str) -> String {
    let is_token = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_');
    let mut redacted = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find(is_token) {
        let (before, tail) = rest.split_at(start);
        let (token, mut after) = tail.split_at(tail.find(|c| !is_token(c)).unwrap_or(tail.len()));
        redacted.push_str(before);
        // A webhook secret is Base64, whose slashes JSON may escape.
        let webhook = token.starts_with("whsec_");
        if webhook {
            after =
                after.trim_start_matches(|c| is_token(c) || matches!(c, '+' | '/' | '=' | '\\'));
        }
        let secret = webhook || token.starts_with("sk-") || token.starts_with("ek_");
        redacted.push_str(if secret { "***" } else { token });
        rest = after;
    }
    redacted.push_str(rest);
    redacted
}

/// Convert an error that came up while reading a reply
pub(crate) fn body_error(error: reqwest::Error) -> OpenAIError {
    if error.is_timeout() {
        OpenAIError::Timeout("the reply didn't arrive completely in time".to_string())
    } else {
        error.into()
    }
}

/// Like [`body_error`], with a description of what was being read
pub(crate) fn described_body_error(context: &str, error: reqwest::Error) -> OpenAIError {
    if error.is_timeout() {
        body_error(error)
    } else {
        OpenAIError::RequestError(format!("{context}: {error}"))
    }
}

impl HttpClient {
    /// Read the whole body of a reply, whatever it holds
    pub(crate) async fn read_bytes(&self, response: reqwest::Response) -> Result<bytes::Bytes> {
        let status = response.status();
        if status.is_success() {
            response.bytes().await.map_err(body_error)
        } else {
            self.handle_error_response(response, status).await
        }
    }

    /// Handle error response by extracting text and parsing as API error
    pub(crate) async fn handle_error_response<T>(
        &self,
        response: reqwest::Response,
        status: reqwest::StatusCode,
    ) -> Result<T> {
        // The timeout of a streamed request ends with its headers, so it's applied anew.
        let text = async { response.text().await.ok() };
        let error_text = match self.options().timeout {
            Some(limit) => tokio::time::timeout(limit, text).await.ok().flatten(),
            None => text.await,
        }
        .unwrap_or_else(|| "Unknown error".to_string());

        // Try to parse as API error response
        serde_json::from_str::<crate::error::ApiErrorResponse>(&error_text).map_or_else(
            |_| {
                Err(OpenAIError::ApiError {
                    status: status.as_u16(),
                    message: error_text,
                })
            },
            |api_error| Err(OpenAIError::from_api_response(status.as_u16(), api_error)),
        )
    }

    /// Handle API response and convert to the desired type
    pub async fn handle_response<T>(&self, response: reqwest::Response) -> Result<T>
    where
        T: DeserializeOwned,
    {
        let status = response.status();

        if status.is_success() {
            let text = response.text().await.map_err(body_error)?;
            let body = if text.trim().is_empty() {
                "null"
            } else {
                &text
            };
            serde_json::from_str(body).map_err(|e| {
                OpenAIError::ParseError(redact(&format!(
                    "Failed to parse response: {e}. Response: {text}"
                )))
            })
        } else {
            self.handle_error_response(response, status).await
        }
    }

    /// Extract raw content from a successful response
    async fn extract_raw_content<F, R>(
        &self,
        response: reqwest::Response,
        status: reqwest::StatusCode,
        extractor: F,
        error_context: &str,
    ) -> Result<R>
    where
        F: FnOnce(
            reqwest::Response,
        )
            -> futures::future::BoxFuture<'static, std::result::Result<R, reqwest::Error>>,
        R: 'static,
    {
        if status.is_success() {
            extractor(response)
                .await
                .map_err(|error| described_body_error(error_context, error))
        } else {
            self.handle_error_response(response, status).await
        }
    }

    /// Make a GET request and return raw text content
    pub async fn get_text(&self, path: &str) -> Result<String> {
        let url = self.build_simple_url(path);
        let headers = self.build_headers()?;

        let response = self
            .send_managed(self.client().get(&url).headers(headers))
            .await?;
        let status = response.status();

        self.extract_raw_content(
            response,
            status,
            |r| Box::pin(async move { r.text().await }),
            "Failed to read response text",
        )
        .await
    }

    /// Make a GET request and return raw bytes
    pub async fn get_bytes(&self, path: &str) -> Result<Vec<u8>> {
        let url = self.build_simple_url(path);
        let headers = self.build_headers()?;

        let response = self
            .send_managed(self.client().get(&url).headers(headers))
            .await?;
        let status = response.status();

        self.extract_raw_content(
            response,
            status,
            |r| Box::pin(async move { r.bytes().await.map(|b| b.to_vec()) }),
            "Failed to read response bytes",
        )
        .await
    }

    /// Make a POST request and return raw bytes with content type
    pub async fn post_bytes_with_content_type<B>(
        &self,
        path: &str,
        body: &B,
    ) -> Result<(Vec<u8>, String)>
    where
        B: serde::Serialize,
    {
        let url = self.build_simple_url(path);
        let headers = self.build_headers()?;

        let response = self
            .send_managed(self.client().post(&url).headers(headers).json(body))
            .await?;

        let status = response.status();
        if status.is_success() {
            let content_type = response
                .headers()
                .get("content-type")
                .and_then(|v| v.to_str().ok())
                .unwrap_or("application/octet-stream")
                .to_string();

            let bytes = response
                .bytes()
                .await
                .map_err(|error| described_body_error("Failed to read response bytes", error))?;

            Ok((bytes.to_vec(), content_type))
        } else {
            self.handle_error_response(response, status).await
        }
    }
}

#[cfg(test)]
mod tests {
    use super::redact;

    #[test]
    fn keys_are_masked_and_the_rest_is_kept() {
        assert_eq!(
            redact(r#"{"value":"ek_68af-1_x","key":"sk-proj-1","task":"desk-1 é"}"#),
            r#"{"value":"***","key":"***","task":"desk-1 é"}"#
        );
        assert_eq!(
            redact(r#"{"a":"whsec_c2Vj+mV0/c2V\/y==","b":1} whsec_x"#),
            r#"{"a":"***","b":1} ***"#
        );
        assert_eq!(redact(""), "");
    }
}
