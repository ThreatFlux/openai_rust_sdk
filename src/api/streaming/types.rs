//! Stream types and event definitions for the OpenAI Streaming API

use crate::error::Result;
use crate::models::functions::FunctionCall;
use crate::models::responses::{ResponseResult, StreamChunk};
use futures::Stream;
use std::pin::Pin;

/// Streaming response from `OpenAI` API
pub type ResponseStream = Pin<Box<dyn Stream<Item = Result<StreamChunk>> + Send>>;

/// Streaming response with function calling support
pub type FunctionStream = Pin<Box<dyn Stream<Item = Result<FunctionStreamEvent>> + Send>>;

/// Stream event types for fine-grained control
#[derive(Debug, Clone)]
pub enum StreamEventType {
    /// Response stream has started. This crate's streams don't have it: the ID is in `Completed`.
    Started {
        /// Unique identifier for the response
        response_id: String,
    },
    /// Incremental content delta received
    Delta {
        /// The content fragment
        content: String,
    },
    /// The model declines to answer. Like text, a refusal can come in several pieces.
    Refusal {
        /// The piece of the refusal
        refusal: String,
    },
    /// The answer ended. It may have been cut off: see [`ResponseResult::is_incomplete`].
    Completed {
        /// The ID, model and finish reason. It has no text or refusal: collect these from the
        /// `Delta` and `Refusal` events before it.
        response: ResponseResult,
    },
    /// Error occurred during streaming. This crate's streams end with an `Err` item instead.
    Error {
        /// Error message describing what went wrong
        message: String,
    },
}

/// Events for function calling streams
#[derive(Debug, Clone)]
pub enum FunctionStreamEvent {
    /// Regular content delta
    ContentDelta {
        /// The content text being streamed
        content: String,
    },
    /// Function call started
    FunctionCallStarted {
        /// Unique identifier for this function call
        call_id: String,
        /// Name of the function being called
        function_name: String,
    },
    /// Function call arguments delta
    FunctionCallArgumentsDelta {
        /// Unique identifier for this function call
        call_id: String,
        /// Incremental arguments data for the function call
        arguments_delta: String,
    },
    /// Function call completed. A call that was cut off is only in the final response.
    ///
    /// The rest of the answer can still end early. Wait for [`Completed`](Self::Completed) and
    /// check its response before you run the call.
    FunctionCallCompleted {
        /// The completed function call
        call: FunctionCall,
    },
    /// The answer ended. It may have been cut off: see [`ResponseResult::is_incomplete`].
    Completed {
        /// The final response result
        response: ResponseResult,
    },
    /// Error occurred. The streams of this crate end with an `Err` item instead.
    Error {
        /// Error message describing what went wrong
        message: String,
    },
}

/// Builder for accumulating function call deltas
#[derive(Debug, Clone)]
pub(crate) struct FunctionCallBuilder {
    /// ID of the function call
    pub call_id: Option<String>,
    /// Name of the function being called
    pub name: Option<String>,
    /// JSON arguments of a function, or the raw input of a custom tool. `None` until a piece
    /// has them, even if they're empty.
    pub arguments: Option<String>,
    /// Whether the start of the call was reported
    pub started: bool,
}

impl FunctionCallBuilder {
    /// Create a new function call builder
    pub fn new() -> Self {
        Self {
            call_id: None,
            name: None,
            arguments: None,
            started: false,
        }
    }

    /// Build the call if it has everything. If the answer was cut off, the arguments can be
    /// missing.
    pub fn build(self, is_cut_off: bool) -> Option<FunctionCall> {
        let arguments = self.arguments.or_else(|| is_cut_off.then(String::new))?;
        Some(FunctionCall::new(self.call_id?, self.name?, arguments))
    }
}

impl Default for FunctionCallBuilder {
    fn default() -> Self {
        Self::new()
    }
}

/// Processing state for function streams
#[derive(Debug, Clone)]
pub enum StreamProcessingState {
    /// Processing active stream chunks
    Processing,
    /// Stream has completed or encountered error
    Completed,
}
