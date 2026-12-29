//! Typed server-sent event streams

use crate::error::{OpenAIError, Result};
use eventsource_stream::Eventsource;
use futures::StreamExt;
use serde_json::Value;
use std::pin::Pin;

/// Events decoded from a streamed reply.
///
/// Dropping the stream closes the HTTP response.
pub type EventStream<T> = Pin<Box<dyn futures::Stream<Item = Result<T>> + Send>>;

/// Decode the events of a streamed reply.
///
/// The API ignores `stream` for some models and answers with plain JSON, which
/// is an error here because the caller would otherwise see an empty stream.
pub(crate) fn decode_events<T>(response: reqwest::Response) -> Result<EventStream<T>>
where
    T: TryFrom<Value, Error = OpenAIError> + Send + 'static,
{
    let is_json = response
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.starts_with("application/json"));
    if is_json {
        return Err(OpenAIError::streaming(
            "the API answered with plain JSON; the model may not support streaming",
        ));
    }
    let stream = response
        .bytes_stream()
        .eventsource()
        .take_while(|event| {
            futures::future::ready(!matches!(event, Ok(event) if event.data.trim() == "[DONE]"))
        })
        .filter_map(|event| {
            futures::future::ready(match event {
                Ok(event) if event.event == "ping" => None,
                Ok(event) => Some(decode_event(&event.data)),
                Err(error) => Some(Err(OpenAIError::streaming(error.to_string()))),
            })
        });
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
