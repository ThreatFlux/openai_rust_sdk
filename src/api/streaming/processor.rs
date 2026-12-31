//! Function events from streamed replies

use crate::api::legacy_responses::ensure_answered;
use crate::api::responses_v2::ResponsesEventStream;
use crate::error::{OpenAIError, Result};
use crate::models::functions::FunctionCall;
use crate::models::responses_v2::{
    ResponseObject, ResponseStreamEvent, finished_call_of, function_call_of, is_cut_off,
    to_legacy_response,
};
use futures::StreamExt;
use std::collections::{HashMap, HashSet};

use super::function_state::FunctionStreamState;
use super::types::{FunctionStream, FunctionStreamEvent, ResponseStream};

/// Reads function calls from a streamed reply
pub struct FunctionStreamProcessor;

impl FunctionStreamProcessor {
    /// Create a new function stream from a response stream.
    ///
    /// The stream ends after `Completed` or the first error.
    pub fn into_function_stream(mut stream: ResponseStream) -> FunctionStream {
        Box::pin(async_stream::try_stream! {
            let mut state = FunctionStreamState::default();
            while let Some(chunk) = stream.next().await {
                for event in state.process_chunk(&chunk?)? {
                    yield event;
                }
                if state.is_finished() {
                    return;
                }
            }
            Err(ended_early())?;
        })
    }

    /// Create a function stream from a response stream
    pub fn from_response_stream(stream: ResponseStream) -> FunctionStream {
        Self::into_function_stream(stream)
    }

    /// Create a function stream from the events of the Responses API
    pub(crate) fn from_responses_events(mut stream: ResponsesEventStream) -> FunctionStream {
        Box::pin(async_stream::try_stream! {
            let mut calls = StreamedCalls::default();
            while let Some(event) = stream.next().await {
                let (event, is_last) = function_event(event?, &mut calls)?;
                if let Some(event) = event {
                    yield event;
                }
                if is_last {
                    return;
                }
            }
            Err(ended_early())?;
        })
    }
}

/// The calls that a stream of the Responses API has told of
#[derive(Default)]
struct StreamedCalls {
    /// Their IDs by output index, since argument deltas name the output item and not the call
    begun: HashMap<u32, String>,
    /// IDs of the finished ones
    finished: HashSet<String>,
}

impl StreamedCalls {
    /// Report a finished call. A second one with its ID is an error, because whoever runs each
    /// finished call would run one twice.
    fn finish(&mut self, call: FunctionCall) -> Result<FunctionStreamEvent> {
        if self.finished.insert(call.call_id.clone()) {
            Ok(FunctionStreamEvent::FunctionCallCompleted { call })
        } else {
            Err(OpenAIError::parsing("two tool calls have the same ID"))
        }
    }
}

/// The error for a stream without an end
pub(super) fn ended_early() -> OpenAIError {
    OpenAIError::streaming("the stream ended before the answer was complete")
}

/// Convert an event of the Responses API, and say whether it is the last one
fn function_event(
    event: ResponseStreamEvent,
    calls: &mut StreamedCalls,
) -> Result<(Option<FunctionStreamEvent>, bool)> {
    let event = match event {
        ResponseStreamEvent::OutputTextDelta { delta, .. } => {
            Some(FunctionStreamEvent::ContentDelta { content: delta })
        }
        ResponseStreamEvent::OutputItemAdded {
            output_index, item, ..
        } => function_call_of(&item).map(|call| {
            calls.begun.insert(output_index, call.call_id.clone());
            FunctionStreamEvent::FunctionCallStarted {
                call_id: call.call_id,
                function_name: call.name,
            }
        }),
        ResponseStreamEvent::FunctionCallArgumentsDelta {
            output_index,
            delta,
            ..
        }
        | ResponseStreamEvent::CustomToolCallInputDelta {
            output_index,
            delta,
            ..
        } => calls.begun.get(&output_index).map(|call_id| {
            FunctionStreamEvent::FunctionCallArgumentsDelta {
                call_id: call_id.clone(),
                arguments_delta: delta,
            }
        }),
        ResponseStreamEvent::OutputItemDone { item, .. } if !is_cut_off(&item) => {
            let call = finished_call_of(&item).map_err(OpenAIError::parsing)?;
            call.map(|call| calls.finish(call)).transpose()?
        }
        ResponseStreamEvent::ResponseCompleted { response, .. }
        | ResponseStreamEvent::ResponseIncomplete { response, .. } => {
            return Ok((Some(completed(&response)?), true));
        }
        other => {
            check_failure(other)?;
            None
        }
    };
    Ok((event, false))
}

/// Turn an event that reports a failure into an error
fn check_failure(event: ResponseStreamEvent) -> Result<()> {
    match event {
        ResponseStreamEvent::ResponseFailed { response, .. } => {
            ensure_answered(&response)?;
            Err(OpenAIError::streaming("the response failed"))
        }
        ResponseStreamEvent::StreamError { error, .. } => {
            let message = error.message.or(error.code);
            Err(OpenAIError::streaming(message.unwrap_or_else(|| {
                "the stream reported an error".to_string()
            })))
        }
        _ => Ok(()),
    }
}

/// The event that ends the stream
fn completed(response: &ResponseObject) -> Result<FunctionStreamEvent> {
    ensure_answered(response)?;
    Ok(FunctionStreamEvent::Completed {
        response: to_legacy_response(response),
    })
}
