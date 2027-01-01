//! Lossless events preserve fields absent from the compatibility event enum.

use super::ResponseStreamEvent;
use super::multi_agent::agent_name;
use crate::error::{OpenAIError, Result, read_value};
use crate::models::shapes::Unmodeled;
use serde_json::{Map, Value};

/// A typed Responses event together with its original wire payload.
///
/// The compatibility enum's `Unknown` remains a unit variant. Inspect `payload`
/// for future event types and additional fields on known events. Known malformed
/// events are errors rather than being converted to `Unknown`.
#[derive(Debug, Clone)]
pub struct ResponseStreamEnvelope {
    /// Parsed compatibility event.
    pub event: ResponseStreamEvent,
    /// Complete original JSON event, including unknown properties.
    pub payload: Unmodeled<Value>,
    /// JSON `type` discriminator.
    pub event_type: String,
    /// Sequence number when supplied by the service.
    pub sequence_number: Option<u64>,
    /// SSE event name, which can differ from the JSON discriminator.
    pub sse_event: String,
    /// Last event ID delivered by the SSE framing layer.
    pub sse_id: String,
    /// Suggested SSE reconnection interval. No automatic reconnect is performed.
    pub sse_retry: Option<std::time::Duration>,
}

impl ResponseStreamEnvelope {
    /// Parse a JSON event without an HTTP transport.
    pub fn from_payload(payload: Value) -> Result<Self> {
        let event_type = payload
            .get("type")
            .and_then(Value::as_str)
            .filter(|value| !value.is_empty())
            .ok_or_else(|| OpenAIError::streaming("Responses event has no type"))?
            .to_owned();
        let sequence_number = parse_sequence_number(&payload)?;
        let normalized = normalize_error(&event_type, &payload)?;
        let event = read_value(&normalized).map_err(OpenAIError::Json)?;
        Ok(Self {
            event,
            payload: payload.into(),
            event_type,
            sequence_number,
            sse_event: String::new(),
            sse_id: String::new(),
            sse_retry: None,
        })
    }

    /// ID of the output item that the event belongs to
    #[must_use]
    pub fn item_id(&self) -> Option<&str> {
        self.payload.get("item_id")?.as_str()
    }

    /// Index of the content part that the event belongs to
    #[must_use]
    pub fn content_index(&self) -> Option<u64> {
        self.payload.get("content_index")?.as_u64()
    }

    /// Log probabilities of the text in the event
    #[must_use]
    pub fn logprobs(&self) -> Option<&Vec<Value>> {
        self.payload.get("logprobs")?.as_array()
    }

    /// Name of the agent behind the event in a multi-agent response
    #[must_use]
    pub fn agent_name(&self) -> Option<&str> {
        agent_name(self.payload.get("agent"))
    }

    /// Attach transport metadata to a decoded JSON event.
    pub(crate) fn from_sse(event: crate::api::sse::SseEvent) -> Result<Self> {
        let mut envelope = Self::from_payload(serde_json::from_str(&event.data)?)?;
        envelope.sse_event = event.event;
        envelope.sse_id = event.id;
        envelope.sse_retry = event.retry;
        Ok(envelope)
    }
}

/// Accept absent sequence metadata, but reject an invalid supplied value.
fn parse_sequence_number(payload: &Value) -> Result<Option<u64>> {
    match payload.get("sequence_number") {
        None => Ok(None),
        Some(value) => value
            .as_u64()
            .map(Some)
            .ok_or_else(|| OpenAIError::streaming("Invalid Responses event sequence number")),
    }
}

/// Translate current flat errors while preserving the untouched original payload.
fn normalize_error(event_type: &str, payload: &Value) -> Result<Value> {
    if event_type != "error" {
        return Ok(payload.clone());
    }
    if let Some(error) = payload.get("error").filter(|error| !error.is_null()) {
        if error.get("message").and_then(Value::as_str).is_none() {
            return Err(OpenAIError::streaming(
                "Responses error event has no message",
            ));
        }
        return Ok(payload.clone());
    }
    if payload.get("message").and_then(Value::as_str).is_none() {
        return Err(OpenAIError::streaming(
            "Responses error event has no message",
        ));
    }
    Ok(nest_error(payload))
}

/// Copy the fields of a flat error event into an `error` object
pub fn nest_error(payload: &Value) -> Value {
    let mut normalized = payload.clone();
    let mut error = Map::new();
    for field in ["code", "message", "param"] {
        if let Some(value) = payload.get(field) {
            error.insert(field.into(), value.clone());
        }
    }
    normalized["error"] = Value::Object(error);
    normalized
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures::StreamExt;
    use serde_json::json;

    #[tokio::test]
    async fn split_utf8_crlf_and_multiline_data_preserve_the_complete_event() {
        let payload = json!({"type":"response.future_fixture","sequence_number":1,"text":"🦀"});
        let raw = "event: response.future_fixture\r\nid: split_fixture\r\ndata: {\r\ndata: \"type\":\"response.future_fixture\",\r\ndata: \"sequence_number\":1,\"text\":\"🦀\"}\r\n\r\n";
        // One byte per chunk splits every multi-byte character and CRLF boundary.
        let chunks = raw
            .bytes()
            .map(|byte| Ok::<_, std::io::Error>(bytes::Bytes::from(vec![byte])));
        let mut stream = Box::pin(crate::api::sse::decode(futures::stream::iter(chunks)));
        let event = stream.next().await.unwrap().unwrap();
        let envelope = ResponseStreamEnvelope::from_sse(event).unwrap();
        assert_eq!(envelope.payload, payload);
        assert_eq!(envelope.sse_id, "split_fixture");
        assert!(stream.next().await.is_none());
    }
}
