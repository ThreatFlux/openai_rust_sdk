//! Events of an agent session, with their original JSON

use crate::error::{OpenAIError, Result, read_value};
use crate::models::agents::AgentSessionEvent;
use crate::models::shapes::Unmodeled;
use futures::{Stream, StreamExt};
use serde_json::Value;
use std::pin::Pin;

/// Live events of an agent session. Dropping the stream closes the connection.
pub type AgentEventStream = Pin<Box<dyn Stream<Item = Result<AgentEventEnvelope>> + Send>>;

/// One session event: typed, and as received
#[derive(Debug, Clone)]
pub struct AgentEventEnvelope {
    /// Typed event. A new event type, or one with a shape this SDK doesn't know,
    /// arrives as [`AgentSessionEvent::Other`].
    pub event: AgentSessionEvent,
    /// The complete JSON of the event
    pub payload: Unmodeled<Value>,
    /// JSON `type` of the event
    pub event_type: String,
    /// ID of the event
    pub event_id: Option<String>,
    /// Name in the event stream framing
    pub sse_event: String,
    /// ID in the event stream framing
    pub sse_id: String,
}

impl AgentEventEnvelope {
    /// Decode one JSON event
    ///
    /// # Errors
    ///
    /// Returns an error if the event has no `type`, with the server's message if it is an
    /// error.
    pub fn from_payload(payload: Value) -> Result<Self> {
        let text = |name: &str| payload.get(name).and_then(Value::as_str).map(str::to_owned);
        let event_type = text("type").ok_or_else(|| {
            let message = payload.pointer("/error/message").and_then(Value::as_str);
            OpenAIError::streaming(message.unwrap_or("Agent session event has no type"))
        })?;
        Ok(Self {
            event: read_value(&payload).map_err(OpenAIError::Json)?,
            event_type,
            event_id: text("event_id"),
            payload: payload.into(),
            sse_event: String::new(),
            sse_id: String::new(),
        })
    }
}

/// Decode the events of a session stream
pub(super) fn decode(
    events: impl Stream<Item = Result<crate::api::sse::SseEvent>> + Send + 'static,
) -> AgentEventStream {
    Box::pin(events.map(|event| {
        let event = event?;
        let mut envelope = AgentEventEnvelope::from_payload(serde_json::from_str(&event.data)?)?;
        envelope.sse_event = event.event;
        envelope.sse_id = event.id;
        Ok(envelope)
    }))
}
