use crate::api::base::HttpClient;
use crate::api::common::{
    ApiClientConstructors, ListQueryParams, StandardListParams, build_list_query_params,
};
use crate::api::shared_utilities::EnumConverter;
use crate::api::sse::sse_events;
use crate::error::{OpenAIError, Result};
use crate::models::responses_v2::{
    CompactResponseRequest, CompactedResponse, ContentPart, CreateResponseRequest,
    InputTokenCountResponse, ResponseCreateOptions, ResponseInput, ResponseItem, ResponseObject,
    ResponseStreamEnvelope, ResponseStreamEvent,
};
use crate::{De, Ser};
use futures::StreamExt as FuturesStreamExt;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::pin::Pin;
use tokio::sync::mpsc;
use tokio_stream::wrappers::UnboundedReceiverStream;

/// Streaming response type for the Responses API
pub type ResponsesEventStream =
    Pin<Box<dyn futures::Stream<Item = Result<ResponseStreamEvent>> + Send>>;

/// Lossless SSE stream retaining each event payload and transport metadata.
pub type ResponsesEnvelopeStream =
    Pin<Box<dyn futures::Stream<Item = Result<ResponseStreamEnvelope>> + Send>>;

/// Client for the modern `/v1/responses` API surface
#[derive(Clone)]
pub struct ResponsesApiV2 {
    /// The HTTP client used for making API requests
    http_client: HttpClient,
}

impl ApiClientConstructors for ResponsesApiV2 {
    fn from_http_client(http_client: HttpClient) -> Self {
        Self { http_client }
    }
}

impl ResponsesApiV2 {
    /// Create a new response
    pub async fn create_response(&self, request: &CreateResponseRequest) -> Result<ResponseObject> {
        let payload = request.to_payload()?;
        self.http_client.post("/v1/responses", &payload).await
    }

    /// Create a response with current options without changing the legacy request layout.
    pub async fn create_response_with_options(
        &self,
        request: &CreateResponseRequest,
        options: &ResponseCreateOptions,
    ) -> Result<ResponseObject> {
        self.http_client
            .post("/v1/responses", &options.to_payload(request)?)
            .await
    }

    /// Create a streaming response using SSE
    pub async fn stream_response(
        &self,
        request: &CreateResponseRequest,
    ) -> Result<ResponsesEventStream> {
        let stream = self.stream_response_envelopes(request).await?;
        Ok(Box::pin(
            stream.map(|event| event.map(|envelope| envelope.event)),
        ))
    }

    /// Stream typed events alongside their complete JSON and SSE metadata.
    ///
    /// Unknown event types retain their payload. Dropping the stream releases
    /// the HTTP response; no producer task continues reading in the background.
    pub async fn stream_response_envelopes(
        &self,
        request: &CreateResponseRequest,
    ) -> Result<ResponsesEnvelopeStream> {
        self.stream_response_envelopes_with_options(request, &ResponseCreateOptions::default())
            .await
    }

    /// Stream lossless SSE events with automatic compaction and cache-retention options.
    pub async fn stream_response_envelopes_with_options(
        &self,
        request: &CreateResponseRequest,
        options: &ResponseCreateOptions,
    ) -> Result<ResponsesEnvelopeStream> {
        let mut streaming_request = request.clone();
        streaming_request.stream = Some(true);
        let payload = options.to_payload(&streaming_request)?;
        let response = self
            .http_client
            .post_stream("/v1/responses", &payload)
            .await?;
        Ok(envelope_stream(response.bytes_stream()))
    }

    /// Retrieve a response by ID
    pub async fn retrieve_response(
        &self,
        response_id: impl AsRef<str>,
        include: Option<Vec<String>>,
    ) -> Result<ResponseObject> {
        let mut query: Vec<(String, String)> = Vec::new();
        if let Some(include) = include
            && !include.is_empty()
        {
            query.push(("include".into(), include.join(",")));
        }
        self.http_client
            .get_with_query(&format!("/v1/responses/{}", response_id.as_ref()), &query)
            .await
    }

    /// Delete a stored response
    pub async fn delete_response(&self, response_id: impl AsRef<str>) -> Result<DeleteResponseAck> {
        let url = format!("/v1/responses/{}", response_id.as_ref());
        self.http_client.delete(&url).await
    }

    /// Cancel a background response execution
    pub async fn cancel_response(&self, response_id: impl AsRef<str>) -> Result<ResponseObject> {
        let url = format!("/v1/responses/{}/cancel", response_id.as_ref());
        self.http_client.post(&url, &Value::Null).await
    }

    /// Query the compatibility stored-response listing endpoint.
    ///
    /// `GET /v1/responses` is not listed in the current official Responses
    /// reference. This existing convenience is retained for compatible custom
    /// servers; it does not establish support for an official list operation.
    pub async fn list_responses(&self, params: &ListResponsesParams) -> Result<ResponseList> {
        let mut query = build_list_query_params(params);
        if let Some(model) = &params.model {
            query.push(("model".into(), model.clone()));
        }
        if let Some(status) = &params.status {
            query.push(("status".into(), status.clone()));
        }
        self.http_client
            .get_with_query("/v1/responses", &query)
            .await
    }

    /// Compact a conversation with the current Responses compaction endpoint.
    ///
    /// The request is sent to `POST /v1/responses/compact`; compaction is based on
    /// the supplied model and input (or a previous response identifier).
    pub async fn compact_response(
        &self,
        request: &CreateResponseRequest,
    ) -> Result<ResponseObject> {
        let body = CompactResponseRequest::try_from(request)?.to_payload()?;
        self.http_client.post("/v1/responses/compact", &body).await
    }

    /// Compact context using the dedicated request and `response.compaction` model.
    pub async fn compact_context(
        &self,
        request: &CompactResponseRequest,
    ) -> Result<CompactedResponse> {
        self.http_client
            .post("/v1/responses/compact", &request.to_payload()?)
            .await
    }

    /// Count input tokens for a Responses request.
    ///
    /// Returns the number of tokens consumed by the request's input.
    pub async fn count_input_tokens(
        &self,
        request: &CreateResponseRequest,
    ) -> Result<InputTokenCountResponse> {
        let body = request.to_input_token_payload()?;
        self.http_client
            .post("/v1/responses/input_tokens", &body)
            .await
    }

    /// List input items used to generate a response
    pub async fn list_response_input_items(
        &self,
        response_id: impl AsRef<str>,
        params: &StandardListParams,
    ) -> Result<ResponseInputItemList> {
        let query = build_list_query_params(params);
        self.http_client
            .get_with_query(
                &format!("/v1/responses/{}/input_items", response_id.as_ref()),
                &query,
            )
            .await
    }
}

/// Acknowledgement returned when deleting a response
#[derive(Debug, Clone, Ser, De)]
pub struct DeleteResponseAck {
    /// Response identifier
    pub id: String,
    /// Object type
    pub object: String,
    /// Whether deletion succeeded
    pub deleted: bool,
}

/// Response list wrapper
#[derive(Debug, Clone, Ser, De)]
pub struct ResponseList {
    /// Object type (`list`)
    pub object: String,
    /// Response objects (or summaries) returned
    pub data: Vec<ResponseObject>,
    /// First identifier in the page
    #[serde(skip_serializing_if = "Option::is_none")]
    pub first_id: Option<String>,
    /// Last identifier in the page
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_id: Option<String>,
    /// Whether additional results are available
    pub has_more: bool,
}

/// Input item list wrapper
#[derive(Debug, Clone, Ser, De)]
pub struct ResponseInputItemList {
    /// Object type (`list`)
    pub object: String,
    /// Items included in the response input
    pub data: Vec<ResponseItem>,
    /// First identifier in the page
    #[serde(skip_serializing_if = "Option::is_none")]
    pub first_id: Option<String>,
    /// Last identifier in the page
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_id: Option<String>,
    /// Whether additional items are available
    pub has_more: bool,
}

/// Parameters used to list responses
#[derive(Debug, Clone, Default)]
pub struct ListResponsesParams {
    /// Standard list parameters (limit/order/after/before)
    pub list: StandardListParams,
    /// Filter responses by status
    pub status: Option<String>,
    /// Filter responses by model name
    pub model: Option<String>,
}

impl ListQueryParams for ListResponsesParams {
    fn limit(&self) -> Option<u32> {
        self.list.limit
    }

    fn order_str(&self) -> Option<&str> {
        self.list.order.as_deref()
    }

    fn after(&self) -> Option<&String> {
        self.list.after.as_ref()
    }

    fn before(&self) -> Option<&String> {
        self.list.before.as_ref()
    }
}

/// Decode envelopes until a terminal marker or framing failure.
fn envelope_stream(
    chunks: impl futures::Stream<Item = reqwest::Result<bytes::Bytes>> + Send + 'static,
) -> ResponsesEnvelopeStream {
    Box::pin(
        sse_events(chunks)
            .take_while(|event| {
                futures::future::ready(!matches!(event, Ok(event) if event.data.trim() == "[DONE]"))
            })
            .filter_map(|event| async move { parse_sse_envelope(event) }),
    )
}

/// Parse an SSE event into a ResponseStreamEvent
///
/// Returns None for ping events (keep-alive), and Some(Result) for data events
#[cfg(test)]
fn parse_sse_event(
    event: std::result::Result<
        eventsource_stream2::Event,
        eventsource_stream2::EventStreamError<reqwest::Error>,
    >,
) -> Option<Result<ResponseStreamEvent>> {
    parse_sse_envelope(event).map(|result| result.map(|envelope| envelope.event))
}

/// Parse one framed event, retaining wire metadata and explicit errors.
fn parse_sse_envelope(
    event: std::result::Result<
        eventsource_stream2::Event,
        eventsource_stream2::EventStreamError<reqwest::Error>,
    >,
) -> Option<Result<ResponseStreamEnvelope>> {
    match event {
        Ok(event) if event.event == "ping" || event.data.trim() == "[DONE]" => None,
        Ok(event) => Some(ResponseStreamEnvelope::from_sse(event)),
        Err(err) => Some(Err(OpenAIError::streaming(err.to_string()))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::responses_v2::CreateResponseRequest;
    use eventsource_stream2::Event;
    use futures::StreamExt;
    use httpmock::prelude::*;
    use serde_json::json;

    #[test]
    fn parse_known_event_returns_variant() {
        let event = Event {
            id: String::new(),
            event: "response.output_text.delta".into(),
            data: json!({
                "type": "response.output_text.delta",
                "response_id": "resp_1",
                "output_index": 0,
                "delta": "Hello"
            })
            .to_string(),
            retry: None,
        };

        let parsed = parse_sse_event(Ok(event)).expect("some").expect("ok");
        match parsed {
            ResponseStreamEvent::OutputTextDelta { delta, .. } => assert_eq!(delta, "Hello"),
            other => panic!("unexpected event: {:?}", other),
        }
    }

    #[test]
    fn parse_current_reasoning_event_returns_typed_variant() {
        let event = Event {
            id: String::new(),
            event: "response.reasoning_summary_text.delta".into(),
            data: json!({
                "type": "response.reasoning_summary_text.delta",
                "item_id": "rs_1",
                "output_index": 0,
                "summary_index": 0,
                "delta": "Planning",
                "sequence_number": 1
            })
            .to_string(),
            retry: None,
        };

        let parsed = parse_sse_event(Ok(event)).expect("some").expect("ok");
        match parsed {
            ResponseStreamEvent::ReasoningSummaryTextDelta { delta, .. } => {
                assert_eq!(delta, "Planning");
            }
            other => panic!("unexpected event: {:?}", other),
        }
    }

    #[test]
    fn parse_error_event_maps_to_stream_error() {
        let event = Event {
            id: String::new(),
            event: "response.failed".into(),
            data: json!({
                "type": "response.failed",
                "event_id": null,
                "response": {
                    "id": "resp_2",
                    "object": "response",
                    "created_at": 0,
                    "status": "failed",
                    "error": {"message": "bad"},
                    "output": [],
                    "model": null,
                    "usage": null
                }
            })
            .to_string(),
            retry: None,
        };

        let parsed = parse_sse_event(Ok(event)).expect("some").expect("ok");
        assert!(matches!(parsed, ResponseStreamEvent::ResponseFailed { .. }));
    }

    #[tokio::test]
    async fn parse_event_error_surface() {
        for raw in [
            b"data: \xff\n\n".as_slice(),
            b"data: \xff",
            b"\xef",
            b"\xef\xbb",
        ] {
            let chunks = [Ok(bytes::Bytes::from_static(raw))];
            let mut events = envelope_stream(futures::stream::iter(chunks));
            assert!(events.next().await.unwrap().is_err());
            assert!(events.next().await.is_none());
        }
        // A valid but unfinished event must not be dispatched at EOF.
        for raw in [b"data: {}".as_slice(), b"data: {}\n"] {
            let chunks = [Ok(bytes::Bytes::from_static(raw))];
            let mut events = envelope_stream(futures::stream::iter(chunks));
            assert!(events.next().await.is_none());
        }
    }

    #[tokio::test]
    async fn split_bom_preserves_first_field() {
        for split in [1, 2] {
            for first in [
                "data: {\"type\":\"response.future_fixture\"}\n",
                "event: fixture\ndata: {\"type\":\"response.future_fixture\"}\n",
            ] {
                let raw = bytes::Bytes::from(format!("\u{feff}{first}\n"));
                let chunks = [
                    Ok(raw.slice(..split)),
                    Ok(bytes::Bytes::new()),
                    Ok(raw.slice(split..)),
                ];
                let mut events = envelope_stream(futures::stream::iter(chunks));
                let envelope = events.next().await.unwrap().unwrap();
                assert_eq!(envelope.payload["type"], "response.future_fixture");
                if first.starts_with("event:") {
                    assert_eq!(envelope.sse_event, "fixture");
                }
                assert!(events.next().await.is_none());
            }
        }
    }

    fn sample_response(text: &str) -> serde_json::Value {
        json!({
            "id": "resp_123",
            "object": "response",
            "created_at": 1,
            "status": "completed",
            "model": "gpt-test",
            "output": [
                {
                    "type": "message",
                    "id": "msg_1",
                    "status": "completed",
                    "role": "assistant",
                    "content": [
                        { "type": "output_text", "text": text }
                    ]
                }
            ],
            "usage": {
                "input_tokens": 1,
                "output_tokens": 2,
                "total_tokens": 3,
                "input_tokens_details": { "cached_tokens": 0 },
                "output_tokens_details": {
                    "reasoning_tokens": 0,
                    "accepted_prediction_tokens": 0,
                    "rejected_prediction_tokens": 0
                }
            }
        })
    }

    #[tokio::test]
    async fn exercise_http_endpoints() {
        let server = MockServer::start_async().await;

        let create_body = sample_response("Created").to_string();
        let retrieve_body = sample_response("Retrieved").to_string();
        let cancel_body = sample_response("Cancelled").to_string();
        let list_body = json!({
            "object": "list",
            "data": [sample_response("Listed")],
            "first_id": "resp_123",
            "last_id": "resp_123",
            "has_more": false
        })
        .to_string();
        let input_items_body = json!({
            "object": "list",
            "data": [{
                "type": "message",
                "id": "msg_123",
                "status": "completed",
                "role": "user",
                "content": [{"type": "input_text", "text": "Hello"}]
            }],
            "first_id": "msg_123",
            "last_id": "msg_123",
            "has_more": false
        })
        .to_string();
        let compact_body = sample_response("Compacted").to_string();
        let input_tokens_body = json!({
            "object": "response.input_tokens",
            "input_tokens": 17
        })
        .to_string();

        let completed_event = json!({
            "type": "response.completed",
            "event_id": null,
            "response": sample_response("Stream done")
        })
        .to_string();
        let delta_event = json!({
            "type": "response.output_text.delta",
            "response_id": "resp_123",
            "output_index": 0,
            "delta": "Stream"
        })
        .to_string();
        let sse_body = format!(
            "\u{feff}event: response.output_text.delta\ndata: {}\n\n\
event: response.completed\ndata: {}\n\n",
            delta_event, completed_event
        );

        let stream_mock = server
            .mock_async(|when, then| {
                when.method(POST)
                    .path("/v1/responses")
                    .header("Accept", "text/event-stream");
                then.status(200)
                    .header("Content-Type", "text/event-stream")
                    .body(&sse_body);
            })
            .await;

        let create_mock = server
            .mock_async(|when, then| {
                when.method(POST).path("/v1/responses");
                then.status(200)
                    .header("Content-Type", "application/json")
                    .body(&create_body);
            })
            .await;

        let retrieve_mock = server
            .mock_async(|when, then| {
                when.method(GET).path("/v1/responses/resp_123");
                then.status(200)
                    .header("Content-Type", "application/json")
                    .body(&retrieve_body);
            })
            .await;

        let cancel_mock = server
            .mock_async(|when, then| {
                when.method(POST).path("/v1/responses/resp_123/cancel");
                then.status(200)
                    .header("Content-Type", "application/json")
                    .body(&cancel_body);
            })
            .await;

        let delete_mock = server
            .mock_async(|when, then| {
                when.method(DELETE).path("/v1/responses/resp_123");
                then.status(200)
                    .header("Content-Type", "application/json")
                    .body("{\"id\":\"resp_123\",\"object\":\"response\",\"deleted\":true}");
            })
            .await;

        let list_mock = server
            .mock_async(|when, then| {
                when.method(GET)
                    .path("/v1/responses")
                    .query_param("status", "completed")
                    .query_param("model", "gpt-4o-mini");
                then.status(200)
                    .header("Content-Type", "application/json")
                    .body(&list_body);
            })
            .await;

        let input_items_mock = server
            .mock_async(|when, then| {
                when.method(GET)
                    .path("/v1/responses/resp_123/input_items")
                    .query_param("limit", "5");
                then.status(200)
                    .header("Content-Type", "application/json")
                    .body(&input_items_body);
            })
            .await;

        let compact_mock = server
            .mock_async(|when, then| {
                when.method(POST).path("/v1/responses/compact");
                then.status(200)
                    .header("Content-Type", "application/json")
                    .body(&compact_body);
            })
            .await;

        let input_tokens_mock = server
            .mock_async(|when, then| {
                when.method(POST).path("/v1/responses/input_tokens");
                then.status(200)
                    .header("Content-Type", "application/json")
                    .body(&input_tokens_body);
            })
            .await;

        let api = ResponsesApiV2::new_with_base_url("test-key", &server.base_url()).unwrap();
        let request = CreateResponseRequest::new_text("gpt-4o-mini", "Hello");

        let created = api.create_response(&request).await.unwrap();
        assert_eq!(created.output_text(), "Created");

        let mut stream = api.stream_response(&request).await.unwrap();
        let mut deltas = 0;
        while let Some(event) = stream.next().await {
            match event.unwrap() {
                ResponseStreamEvent::OutputTextDelta { delta, .. } => {
                    assert_eq!(delta, "Stream");
                    deltas += 1;
                }
                ResponseStreamEvent::ResponseCompleted { response, .. } => {
                    assert_eq!(response.output_text(), "Stream done");
                }
                _ => {}
            }
        }
        assert_eq!(deltas, 1);

        let retrieved = api
            .retrieve_response("resp_123", Some(vec!["output".into()]))
            .await
            .unwrap();
        assert_eq!(retrieved.output_text(), "Retrieved");

        let cancelled = api.cancel_response("resp_123").await.unwrap();
        assert_eq!(cancelled.output_text(), "Cancelled");

        let deleted = api.delete_response("resp_123").await.unwrap();
        assert!(deleted.deleted);

        let list_params = super::ListResponsesParams {
            status: Some("completed".into()),
            model: Some("gpt-4o-mini".into()),
            ..Default::default()
        };
        let listed = api.list_responses(&list_params).await.unwrap();
        assert_eq!(listed.data.len(), 1);

        let standard = super::StandardListParams {
            limit: Some(5),
            ..Default::default()
        };
        let items = api
            .list_response_input_items("resp_123", &standard)
            .await
            .unwrap();
        assert_eq!(items.data.len(), 1);

        let compacted = api.compact_response(&request).await.unwrap();
        assert_eq!(compacted.output_text(), "Compacted");

        let input_tokens = api.count_input_tokens(&request).await.unwrap();
        assert_eq!(input_tokens.input_tokens, 17);

        stream_mock.assert_async().await;
        create_mock.assert_async().await;
        retrieve_mock.assert_async().await;
        cancel_mock.assert_async().await;
        delete_mock.assert_async().await;
        list_mock.assert_async().await;
        input_items_mock.assert_async().await;
        compact_mock.assert_async().await;
        input_tokens_mock.assert_async().await;
    }
}
