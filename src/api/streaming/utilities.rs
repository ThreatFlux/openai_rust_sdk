//! Utility functions for streaming operations

use crate::api::legacy_responses::error_text;
use crate::api::sse::SseEvent;
use crate::error::{OpenAIError, Result, json_problem};
use crate::models::responses::{ResponseChoice, ResponseOutput, ResponseResult, StreamChunk};
use serde::Serialize;

use super::types::{ResponseStream, StreamEventType};

/// Streaming request helper to consolidate JSON streaming setup patterns
///
/// This helper function takes any serializable request and converts it to a JSON value
/// with the "stream": true field added, reducing code duplication across streaming APIs.
///
/// # Arguments
///
/// * `request` - Any type that implements `Serialize`
///
/// # Returns
///
/// * `Result<serde_json::Value>` - The JSON representation with streaming enabled
///
/// # Examples
///
/// ```rust
/// # use serde::Serialize;
/// # use openai_rust_sdk::api::streaming::utilities::to_streaming_json;
/// #
/// #[derive(Serialize)]
/// struct MyRequest {
///     assistant_id: String,
///     instructions: String,
/// }
///
/// # fn main() -> Result<(), openai_rust_sdk::error::OpenAIError> {
/// let request = MyRequest {
///     assistant_id: "asst_123".to_string(),
///     instructions: "Help me".to_string(),
/// };
///
/// let streaming_json = to_streaming_json(&request)?;
/// assert_eq!(streaming_json["stream"], serde_json::Value::Bool(true));
/// # Ok(())
/// # }
/// ```
pub fn to_streaming_json<T: Serialize>(request: &T) -> Result<serde_json::Value> {
    let mut request_json = serde_json::to_value(request).map_err(OpenAIError::Json)?;
    request_json["stream"] = serde_json::Value::Bool(true);
    Ok(request_json)
}

/// Process individual stream events
pub fn process_stream_event(event_result: Result<SseEvent>) -> Option<Result<StreamChunk>> {
    match event_result {
        Ok(event) => {
            if event.data == "[DONE]" {
                return None; // End of stream
            }

            // An answer that fails on the way ends with an error object, or a chunk that holds one.
            let chunk = serde_json::from_str::<serde_json::Value>(&event.data);
            if let Some(message) = chunk.as_ref().ok().and_then(error_text) {
                return Some(Err(OpenAIError::streaming(message)));
            }
            Some(chunk.and_then(serde_json::from_value).map_err(|error| {
                let error = json_problem(&error);
                OpenAIError::streaming(format!("Failed to parse chunk: {error}"))
            }))
        }
        Err(e) => Some(Err(OpenAIError::streaming(format!("Stream error: {e}")))),
    }
}

/// Convert stream chunks to events.
///
/// The response of a `Completed` event holds the finish reason, but no text or refusal: these come
/// in the `Delta` and `Refusal` events before it.
#[must_use]
pub fn chunk_to_events(chunk: StreamChunk) -> Vec<StreamEventType> {
    let mut events = Vec::new();

    for choice in chunk.choices {
        if let Some(content) = choice.delta.content {
            events.push(StreamEventType::Delta { content });
        }
        if let Some(refusal) = choice.delta.refusal {
            events.push(StreamEventType::Refusal { refusal });
        }

        if choice.finish_reason.is_some() {
            events.push(StreamEventType::Completed {
                response: ResponseResult {
                    id: Some(chunk.id.clone()),
                    object: chunk.object.clone(),
                    created: chunk.created,
                    model: chunk.model.clone(),
                    choices: vec![ResponseChoice {
                        index: choice.index,
                        message: ResponseOutput {
                            content: None,
                            refusal: None,
                            tool_calls: None,
                            function_calls: None,
                            structured_data: None,
                            schema_validation: None,
                        },
                        finish_reason: choice.finish_reason.clone(),
                    }],
                    usage: None, // The stream doesn't report it unless asked to
                },
            });
        }
    }

    events
}
