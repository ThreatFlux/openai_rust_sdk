//! Typed server-sent event streams

use crate::error::{OpenAIError, Result};
use futures::StreamExt;
use serde_json::Value;
use std::pin::Pin;

/// Events decoded from a streamed reply.
///
/// Dropping the stream closes the HTTP response.
pub type EventStream<T> = Pin<Box<dyn futures::Stream<Item = Result<T>> + Send>>;

/// Decode the events of a streamed reply
pub(crate) fn decode_events<T>(response: reqwest::Response) -> Result<EventStream<T>>
where
    T: TryFrom<Value, Error = OpenAIError> + Send + 'static,
{
    let stream = crate::api::sse::events(response)?.map(|event| decode_event(&event?.data));
    Ok(Box::pin(stream))
}

/// Decode one event, turning an error event into an error
fn decode_event<T: TryFrom<Value, Error = OpenAIError>>(data: &str) -> Result<T> {
    let event: Value = serde_json::from_str(data)?;
    let error = event.get("error").filter(|error| !error.is_null());
    if error.is_none() && event.get("type").and_then(Value::as_str) != Some("error") {
        return T::try_from(event);
    }
    let message = error
        .unwrap_or(&event)
        .get("message")
        .and_then(Value::as_str)
        .unwrap_or(data);
    Err(OpenAIError::streaming(message))
}
