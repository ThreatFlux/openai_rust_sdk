//! Typed events of a streamed response

use super::{
    AnnotationAdded, AudioDelta, AudioDone, CodeInterpreterCode, ContentPart, McpCallArguments,
    PartialImage, ResponseError, ResponseItem, ResponseObject, ShellCommand, ShellCommandDelta,
    ShellOutputDelta, ShellOutputDone, ToolCallDelta, ToolCallProgress,
};
use crate::{De, Ser};
use serde_json::Value;

/// Wrapper for SSE events returned by the Responses API.
///
/// Older variants leave out some fields, such as the item ID of a text fragment.
/// [`ResponseStreamEnvelope`](super::ResponseStreamEnvelope) gives access to those.
#[derive(Debug, Clone, Ser, De)]
#[serde(tag = "type")]
#[non_exhaustive]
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
        /// Function name. The API documents it only on the output item.
        name: Option<String>,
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
    /// Audio data in Base64.
    #[serde(rename = "response.audio.delta")]
    AudioDelta(AudioDelta),
    /// The audio is complete.
    #[serde(rename = "response.audio.done")]
    AudioDone(AudioDone),
    /// Transcript of the audio.
    #[serde(rename = "response.audio.transcript.delta")]
    AudioTranscriptDelta(AudioDelta),
    /// The transcript is complete.
    #[serde(rename = "response.audio.transcript.done")]
    AudioTranscriptDone(AudioDone),
    /// Code that the model writes.
    #[serde(rename = "response.code_interpreter_call_code.delta")]
    CodeInterpreterCodeDelta(ToolCallDelta),
    /// Complete code.
    #[serde(rename = "response.code_interpreter_call_code.done")]
    CodeInterpreterCodeDone(CodeInterpreterCode),
    /// Code interpreter call started.
    #[serde(rename = "response.code_interpreter_call.in_progress")]
    CodeInterpreterCallInProgress(ToolCallProgress),
    /// Code interpreter runs the code.
    #[serde(rename = "response.code_interpreter_call.interpreting")]
    CodeInterpreterCallInterpreting(ToolCallProgress),
    /// Code interpreter call completed.
    #[serde(rename = "response.code_interpreter_call.completed")]
    CodeInterpreterCallCompleted(ToolCallProgress),
    /// File search started.
    #[serde(rename = "response.file_search_call.in_progress")]
    FileSearchCallInProgress(ToolCallProgress),
    /// File search is searching.
    #[serde(rename = "response.file_search_call.searching")]
    FileSearchCallSearching(ToolCallProgress),
    /// File search completed.
    #[serde(rename = "response.file_search_call.completed")]
    FileSearchCallCompleted(ToolCallProgress),
    /// Web search started.
    #[serde(rename = "response.web_search_call.in_progress")]
    WebSearchCallInProgress(ToolCallProgress),
    /// Web search is searching.
    #[serde(rename = "response.web_search_call.searching")]
    WebSearchCallSearching(ToolCallProgress),
    /// Web search completed.
    #[serde(rename = "response.web_search_call.completed")]
    WebSearchCallCompleted(ToolCallProgress),
    /// Image generation started.
    #[serde(rename = "response.image_generation_call.in_progress")]
    ImageGenerationCallInProgress(ToolCallProgress),
    /// Image is being generated.
    #[serde(rename = "response.image_generation_call.generating")]
    ImageGenerationCallGenerating(ToolCallProgress),
    /// Preview of the image.
    #[serde(rename = "response.image_generation_call.partial_image")]
    ImageGenerationCallPartialImage(PartialImage),
    /// Image generation completed.
    #[serde(rename = "response.image_generation_call.completed")]
    ImageGenerationCallCompleted(ToolCallProgress),
    /// Fragment of the arguments of an MCP call.
    #[serde(rename = "response.mcp_call_arguments.delta")]
    McpCallArgumentsDelta(ToolCallDelta),
    /// Complete arguments of an MCP call.
    #[serde(rename = "response.mcp_call_arguments.done")]
    McpCallArgumentsDone(McpCallArguments),
    /// MCP call started.
    #[serde(rename = "response.mcp_call.in_progress")]
    McpCallInProgress(ToolCallProgress),
    /// MCP call completed.
    #[serde(rename = "response.mcp_call.completed")]
    McpCallCompleted(ToolCallProgress),
    /// MCP call failed.
    #[serde(rename = "response.mcp_call.failed")]
    McpCallFailed(ToolCallProgress),
    /// MCP tools are being listed.
    #[serde(rename = "response.mcp_list_tools.in_progress")]
    McpListToolsInProgress(ToolCallProgress),
    /// MCP tools were listed.
    #[serde(rename = "response.mcp_list_tools.completed")]
    McpListToolsCompleted(ToolCallProgress),
    /// MCP tools could not be listed.
    #[serde(rename = "response.mcp_list_tools.failed")]
    McpListToolsFailed(ToolCallProgress),
    /// Citation added to output text.
    #[serde(rename = "response.output_text.annotation.added")]
    OutputTextAnnotationAdded(AnnotationAdded),
    /// Shell command started.
    #[serde(rename = "response.shell_call_command.added")]
    ShellCallCommandAdded(ShellCommand),
    /// Fragment of a shell command.
    #[serde(rename = "response.shell_call_command.delta")]
    ShellCallCommandDelta(ShellCommandDelta),
    /// Complete shell command.
    #[serde(rename = "response.shell_call_command.done")]
    ShellCallCommandDone(ShellCommand),
    /// Fragment of a shell command's output.
    #[serde(rename = "response.shell_call_output_content.delta")]
    ShellCallOutputContentDelta(ShellOutputDelta),
    /// Complete output of a shell command.
    #[serde(rename = "response.shell_call_output_content.done")]
    ShellCallOutputContentDone(ShellOutputDone),
    /// Context is being compacted.
    #[serde(rename = "response.compaction.compacting")]
    CompactionCompacting(ToolCallProgress),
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
