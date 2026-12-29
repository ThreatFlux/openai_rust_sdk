//! The HTTP calls that the stable and the beta client share

use super::{DeleteResponseAck, ResponseInputItemList, ResponsesEnvelopeStream};
use crate::api::base::{ApiRequest, HttpClient};
use crate::api::common::{StandardListParams, build_list_query_params};
use crate::api::rest::{Query, Rest};
use crate::error::{OpenAIError, Result};
use crate::models::responses_v2::{
    InputTokenCountResponse, ResponseInclude, ResponseObject, ResponseStreamEnvelope,
    RetrieveResponseOptions,
};
use eventsource_stream::Eventsource;
use futures::StreamExt;
use reqwest::Method;
use reqwest::header::{ACCEPT, HeaderValue};
use serde::de::DeserializeOwned;
use serde_json::Value;

/// `OpenAI-Beta` value of the multi-agent beta
const MULTI_AGENT_BETA: &str = "responses_multi_agent=v1";

/// Calls below `/v1/responses`
#[derive(Clone)]
pub(super) struct Endpoints {
    /// Transport, with the beta header if there is one
    rest: Rest,
    /// Whether to call the beta version of each endpoint
    beta: bool,
}

impl Endpoints {
    /// Call the stable endpoints
    pub(super) const fn stable(http: HttpClient) -> Self {
        Self {
            rest: Rest::new(http, None),
            beta: false,
        }
    }

    /// Call the multi-agent beta of the endpoints
    pub(super) const fn beta(http: HttpClient) -> Self {
        Self {
            rest: Rest::new(http, Some(MULTI_AGENT_BETA)),
            beta: true,
        }
    }

    /// Start a request to a path below `/v1/responses`
    fn request(&self, method: Method, segments: &[&str]) -> Result<ApiRequest<'_>> {
        let mut path = vec!["responses"];
        path.extend(segments);
        let request = self.rest.request(method, &path)?;
        Ok(if self.beta {
            request.query([("beta".to_string(), "true".to_string())])
        } else {
            request
        })
    }

    /// `GET` with query parameters
    pub(super) async fn get<T: DeserializeOwned>(
        &self,
        segments: &[&str],
        query: Query,
    ) -> Result<T> {
        let request = self.request(Method::GET, segments)?.query(query);
        Ok(request.send().await?.data)
    }

    /// `POST` with a JSON body
    pub(super) async fn post<T: DeserializeOwned>(
        &self,
        segments: &[&str],
        body: &Value,
    ) -> Result<T> {
        let request = self.request(Method::POST, segments)?.json(body)?;
        Ok(request.send().await?.data)
    }

    /// Create a response and wait for it
    pub(super) async fn create(&self, body: &Value) -> Result<ResponseObject> {
        if body["stream"] == true {
            return Err(OpenAIError::invalid_request(
                "create_response returns the whole response and can't stream; use stream_response",
            ));
        }
        self.post(&[], body).await
    }

    /// Create a response and stream its events
    pub(super) async fn create_stream(&self, body: &Value) -> Result<ResponsesEnvelopeStream> {
        stream(self.request(Method::POST, &[])?.json(body)?).await
    }

    /// Read a stored response
    pub(super) async fn retrieve(&self, id: &str, include: Query) -> Result<ResponseObject> {
        self.get(&[id], include).await
    }

    /// Stream the events of a stored response
    pub(super) async fn retrieve_stream(
        &self,
        id: &str,
        options: &RetrieveResponseOptions,
    ) -> Result<ResponsesEnvelopeStream> {
        let mut query = include_query(&options.include);
        query.push(("stream".to_string(), "true".to_string()));
        if let Some(sequence_number) = options.starting_after {
            query.push(("starting_after".to_string(), sequence_number.to_string()));
        }
        if let Some(on) = options.include_obfuscation {
            query.push(("include_obfuscation".to_string(), on.to_string()));
        }
        stream(self.request(Method::GET, &[id])?.query(query)).await
    }

    /// Delete a stored response
    pub(super) async fn delete(&self, id: &str) -> Result<DeleteResponseAck> {
        let request = self.request(Method::DELETE, &[id])?;
        Ok(request.send().await?.data)
    }

    /// Cancel a background response
    pub(super) async fn cancel(&self, id: &str) -> Result<ResponseObject> {
        let request = self.request(Method::POST, &[id, "cancel"])?;
        Ok(request.send().await?.data)
    }

    /// Count the input tokens of a projected request
    pub(super) async fn count(&self, body: &Value) -> Result<InputTokenCountResponse> {
        self.post(&["input_tokens"], body).await
    }

    /// List the input items of a stored response
    pub(super) async fn input_items(
        &self,
        id: &str,
        params: &StandardListParams,
        include: &[ResponseInclude],
    ) -> Result<ResponseInputItemList> {
        let mut query = build_list_query_params(params);
        query.extend(include_query(include));
        self.get(&[id, "input_items"], query).await
    }
}

/// Write `include` as one query parameter per value
pub(super) fn include_query(include: &[ResponseInclude]) -> Query {
    include
        .iter()
        .map(|value| ("include".to_string(), value.as_str().to_string()))
        .collect()
}

/// Send a request and decode its server-sent events
async fn stream(request: ApiRequest<'_>) -> Result<ResponsesEnvelopeStream> {
    let request = request.header(ACCEPT, HeaderValue::from_static("text/event-stream"));
    let events = request
        .send_raw()
        .await?
        .bytes_stream()
        .eventsource()
        .take_while(|event| {
            std::future::ready(!matches!(event, Ok(event) if event.data.trim() == "[DONE]"))
        })
        .filter_map(|event| std::future::ready(parse_sse_envelope(event)));
    Ok(Box::pin(events))
}

/// Parse one framed event, retaining wire metadata and explicit errors.
pub(super) fn parse_sse_envelope(
    event: std::result::Result<
        eventsource_stream::Event,
        eventsource_stream::EventStreamError<reqwest::Error>,
    >,
) -> Option<Result<ResponseStreamEnvelope>> {
    match event {
        Ok(event) if event.event == "ping" || event.data.trim() == "[DONE]" => None,
        Ok(event) => Some(ResponseStreamEnvelope::from_sse(event)),
        Err(err) => Some(Err(OpenAIError::streaming(err.to_string()))),
    }
}
