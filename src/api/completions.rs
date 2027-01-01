//! # Completions API (legacy)
//!
//! Client for `POST /v1/completions`, which OpenAI has marked as legacy. The base models it
//! was made for have shut down, so it mainly serves compatible servers. Use [`ResponsesApiV2`](crate::api::responses_v2::ResponsesApiV2)
//! for new work.

use crate::api::base::HttpClient;
use crate::api::common::ApiClientConstructors;
use crate::api::rest::{Rest, endpoints};
use crate::error::{OpenAIError, Result, read_value};
use crate::models::completions::{Completion, CompletionRequest};
use futures::{Stream, StreamExt};
use reqwest::Method;
use serde_json::Value;
use std::pin::Pin;

/// Parts of a streamed legacy completion
pub type CompletionStream = Pin<Box<dyn Stream<Item = Result<Completion>> + Send>>;

/// Client for the legacy Completions API
#[derive(Clone)]
pub struct CompletionsApi {
    /// Sends the requests
    rest: Rest,
}

impl ApiClientConstructors for CompletionsApi {
    fn from_http_client(http_client: HttpClient) -> Self {
        Self {
            rest: Rest::new(http_client, None),
        }
    }
}

endpoints! { CompletionsApi {
    /// Continue a prompt (legacy)
    post create_completion(; CompletionRequest) -> Completion = ["completions"];
} }

impl CompletionsApi {
    /// Continue a prompt and stream the text (legacy)
    pub async fn create_completion_stream(
        &self,
        request: &CompletionRequest,
    ) -> Result<CompletionStream> {
        let mut request = request.clone();
        request.extra.insert("stream".to_string(), true.into());
        let call = self
            .rest
            .request(Method::POST, &["completions"])?
            .json(&request)?;
        let events = Rest::stream(call).await?;
        Ok(Box::pin(events.map(|event| decode_part(&event?.data))))
    }
}

/// Decode one part, or the error that the API sent in its place
fn decode_part(data: &str) -> Result<Completion> {
    let part: Value = serde_json::from_str(data)?;
    if let Some(message) = part.pointer("/error/message").and_then(Value::as_str) {
        return Err(OpenAIError::streaming(message));
    }
    read_value(&part).map_err(OpenAIError::Json)
}
