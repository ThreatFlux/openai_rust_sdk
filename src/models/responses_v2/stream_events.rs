//! Typed events of a streamed response

use super::*;

/// Wrapper for SSE events returned by the Responses API
#[derive(Debug, Clone, Ser, De)]
#[serde(tag = "type")]
pub enum ResponseStreamEvent {
    /// Response creation event
    #[serde(rename = "response.created")]
    ResponseCreated {
        event_id: Option<String>,
        response: ResponseObject,
    },
    /// Response accepted and actively processing.
    #[serde(rename = "response.in_progress")]
    ResponseInProgress {
        event_id: Option<String>,
        response: ResponseObject,
        sequence_number: Option<u64>,
    },
    /// Response queued for processing.
    #[serde(rename = "response.queued")]
    ResponseQueued {
        event_id: Option<String>,
        response: ResponseObject,
        sequence_number: Option<u64>,
    },
    /// Response completed event (final payload)
    #[serde(rename = "response.completed")]
    ResponseCompleted {
        event_id: Option<String>,
        response: ResponseObject,
    },
    /// Response failed event with error information
    #[serde(rename = "response.failed")]
    ResponseFailed {
        event_id: Option<String>,
        response: ResponseObject,
    },
    /// Response ended before completion.
    #[serde(rename = "response.incomplete")]
    ResponseIncomplete {
        event_id: Option<String>,
        response: ResponseObject,
        sequence_number: Option<u64>,
    },
    /// Output item added to the response
    #[serde(rename = "response.output_item.added")]
    OutputItemAdded {
        event_id: Option<String>,
        #[serde(default)]
        response_id: String,
        output_index: u32,
        item: ResponseItem,
    },
    /// Output item completed.
    #[serde(rename = "response.output_item.done")]
    OutputItemDone {
        event_id: Option<String>,
        output_index: u32,
        item: ResponseItem,
        sequence_number: Option<u64>,
    },
    /// A new content part was added to an output item.
    #[serde(rename = "response.content_part.added")]
    ContentPartAdded {
        event_id: Option<String>,
        item_id: String,
        output_index: u32,
        content_index: u32,
        part: ContentPart,
        sequence_number: Option<u64>,
    },
    /// An output content part completed.
    #[serde(rename = "response.content_part.done")]
    ContentPartDone {
        event_id: Option<String>,
        item_id: String,
        output_index: u32,
        content_index: u32,
        part: ContentPart,
        sequence_number: Option<u64>,
    },
    /// Output text delta received
    #[serde(rename = "response.output_text.delta")]
    OutputTextDelta {
        event_id: Option<String>,
        #[serde(default)]
        response_id: String,
        output_index: u32,
        delta: String,
    },
    /// Output text completion event
    #[serde(rename = "response.output_text.done")]
    OutputTextDone {
        event_id: Option<String>,
        #[serde(default)]
        response_id: String,
        output_index: u32,
        text: String,
    },
    /// Function-call argument fragment.
    #[serde(rename = "response.function_call_arguments.delta")]
    FunctionCallArgumentsDelta {
        event_id: Option<String>,
        item_id: String,
        output_index: u32,
        delta: String,
        sequence_number: Option<u64>,
    },
    /// Complete function-call arguments.
    #[serde(rename = "response.function_call_arguments.done")]
    FunctionCallArgumentsDone {
        event_id: Option<String>,
        item_id: String,
        name: String,
        output_index: u32,
        arguments: String,
        sequence_number: Option<u64>,
    },
    /// Custom tool input fragment.
    #[serde(rename = "response.custom_tool_call_input.delta")]
    CustomToolCallInputDelta {
        event_id: Option<String>,
        item_id: String,
        output_index: u32,
        delta: String,
        sequence_number: Option<u64>,
    },
    /// Complete custom tool input.
    #[serde(rename = "response.custom_tool_call_input.done")]
    CustomToolCallInputDone {
        event_id: Option<String>,
        item_id: String,
        output_index: u32,
        input: String,
        sequence_number: Option<u64>,
    },
    /// Reasoning summary text fragment.
    #[serde(rename = "response.reasoning_summary_text.delta")]
    ReasoningSummaryTextDelta {
        event_id: Option<String>,
        item_id: String,
        output_index: u32,
        summary_index: u32,
        delta: String,
        sequence_number: Option<u64>,
    },
    /// Complete reasoning summary text.
    #[serde(rename = "response.reasoning_summary_text.done")]
    ReasoningSummaryTextDone {
        event_id: Option<String>,
        item_id: String,
        output_index: u32,
        summary_index: u32,
        text: String,
        sequence_number: Option<u64>,
    },
    /// Reasoning text fragment.
    #[serde(rename = "response.reasoning_text.delta")]
    ReasoningTextDelta {
        event_id: Option<String>,
        item_id: String,
        output_index: u32,
        content_index: u32,
        delta: String,
        sequence_number: Option<u64>,
    },
    /// Complete reasoning text.
    #[serde(rename = "response.reasoning_text.done")]
    ReasoningTextDone {
        event_id: Option<String>,
        item_id: String,
        output_index: u32,
        content_index: u32,
        text: String,
        sequence_number: Option<u64>,
    },
    /// Refusal text fragment.
    #[serde(rename = "response.refusal.delta")]
    RefusalDelta {
        event_id: Option<String>,
        item_id: String,
        output_index: u32,
        content_index: u32,
        delta: String,
        sequence_number: Option<u64>,
    },
    /// Complete refusal text.
    #[serde(rename = "response.refusal.done")]
    RefusalDone {
        event_id: Option<String>,
        item_id: String,
        output_index: u32,
        content_index: u32,
        refusal: String,
        sequence_number: Option<u64>,
    },
    /// Reasoning summary part was added.
    #[serde(rename = "response.reasoning_summary_part.added")]
    ReasoningSummaryPartAdded {
        event_id: Option<String>,
        item_id: String,
        output_index: u32,
        summary_index: u32,
        part: Value,
        sequence_number: Option<u64>,
    },
    /// Reasoning summary part completed.
    #[serde(rename = "response.reasoning_summary_part.done")]
    ReasoningSummaryPartDone {
        event_id: Option<String>,
        item_id: String,
        output_index: u32,
        summary_index: u32,
        part: Value,
        status: Option<String>,
        sequence_number: Option<u64>,
    },
    /// Conversation item created/added event
    #[serde(rename = "conversation.item.created")]
    ConversationItemCreated {
        event_id: Option<String>,
        conversation_id: String,
        item: ResponseItem,
    },
    /// Conversation item completed event
    #[serde(rename = "conversation.item.completed")]
    ConversationItemCompleted {
        event_id: Option<String>,
        conversation_id: String,
        item: ResponseItem,
    },
    /// Rate limit update event
    #[serde(rename = "rate_limits.updated")]
    RateLimitsUpdated {
        event_id: Option<String>,
        payload: Value,
    },
    /// Error event propagated in the stream
    #[serde(rename = "error")]
    StreamError {
        event_id: Option<String>,
        error: ResponseError,
    },
    /// Fallback for forward compatibility
    #[serde(other)]
    Unknown,
}
