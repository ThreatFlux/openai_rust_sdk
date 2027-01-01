#![allow(missing_docs)]

use crate::models::functions::{Tool, ToolChoice};
use crate::models::gpt5::{PromptCacheOptions, ReasoningConfig, TextConfig};
use crate::models::responses::message_types::{
    ImageDetail, Message, MessageContent, MessageContentInput, MessageRole,
};
use crate::models::responses::schema_types::{JsonSchemaSpec, ResponseFormat};
use crate::models::responses::usage_types::{PromptTemplate, PromptVariable};
use crate::models::shapes::Unmodeled;
use crate::models::tools::{EnhancedTool, EnhancedToolChoice};
use crate::schema::SchemaBuilder;

mod current_options;
mod endpoint_requests;
#[allow(deprecated)] // Copies `prompt` until the field is removed.
mod legacy;
mod multi_agent;
mod response_details;
mod stream_envelope;
mod stream_events;
mod stream_payloads;
mod tool_payload;

pub use crate::models::conversations::ConversationInclude as ResponseInclude;
use crate::{De, Ser};
pub use current_options::{
    AccessPrograms, BackgroundOptions, CompletionWindow, ContextManagement, CyberAccessProgram,
    ImageContextCompression, ModerationMode, ModerationOptions, ModerationPolicy, ModerationRule,
    PromptCacheRetention, ResponseCreateOptions, ResponseImageOptions, StorageRouting,
};
pub use endpoint_requests::{
    CompactResponseRequest, CompactedResponse, CompactionTokenDetails, CompactionUsage,
    RetrieveResponseOptions,
};
pub(crate) use legacy::{
    assistant_messages, finished_call_of, function_call_of, is_cut_off, is_unfinished, read_calls,
};
pub use legacy::{from_legacy_request, to_legacy_response};
pub use multi_agent::{
    AgentMessage, MultiAgentAction, MultiAgentCall, MultiAgentCallOutput, MultiAgentConfig,
    MultiAgentItem,
};
pub use response_details::{
    CacheMissReason, ImageGenerationUsage, IncompleteReason, InputRemovalReason,
    InputTransformation, ModerationOutcome, PromptCacheDiagnostics, ResponseModeration,
    ResponseToolUsage, WebSearchToolUsage,
};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, HashMap};
pub use stream_envelope::ResponseStreamEnvelope;
pub(crate) use stream_envelope::nest_error;
pub use stream_events::ResponseStreamEvent;
pub use stream_payloads::{
    AnnotationAdded, AudioDelta, AudioDone, CodeInterpreterCode, McpCallArguments, PartialImage,
    ShellCommand, ShellCommandDelta, ShellOutcome, ShellOutput, ShellOutputDelta, ShellOutputDone,
    ShellOutputText, ToolCallDelta, ToolCallProgress,
};
use tool_payload::{convert_custom_tool, convert_enhanced_tool_choice, convert_tool_choice};

// -----------------------------------------------------------------------------
// Response Objects
// -----------------------------------------------------------------------------

/// Enumeration of high-level response statuses returned by the Responses API
#[derive(Debug, Clone, Copy, PartialEq, Eq, Ser, De, Default)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum ResponseStatus {
    /// The response completed successfully
    Completed,
    /// The response was cancelled by the caller
    Cancelled,
    /// The response failed with an error
    Failed,
    /// The response is still being generated
    #[default]
    InProgress,
    /// The response is queued for processing
    Queued,
    /// The response completed but is missing data
    Incomplete,
    /// A status this crate doesn't know
    #[serde(other)]
    Unknown,
}

/// Error structure returned when a response fails
#[derive(Debug, Clone, Ser, De, Default)]
pub struct ResponseError {
    /// Error code if provided
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    /// Human readable description of the error
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    /// Parameter related to the error where applicable
    #[serde(skip_serializing_if = "Option::is_none")]
    pub param: Option<String>,
    /// Error category/type returned by the API
    #[serde(rename = "type", skip_serializing_if = "Option::is_none")]
    pub error_type: Option<String>,
    /// Any additional fields supplied by the service
    #[serde(flatten)]
    pub extra: Unmodeled<HashMap<String, Value>>,
}

/// Token usage metrics returned by the Responses API
#[derive(Debug, Clone, Ser, De, Default)]
pub struct ResponseUsage {
    /// Number of tokens consumed by the input context
    #[serde(default, rename = "input_tokens", alias = "prompt_tokens")]
    pub input_tokens: u32,
    /// Number of tokens generated in the output
    #[serde(default, rename = "output_tokens", alias = "completion_tokens")]
    pub output_tokens: u32,
    /// Total tokens consumed by the request
    #[serde(default)]
    pub total_tokens: u32,
    /// Detailed metrics for cached or audio input tokens
    #[serde(
        skip_serializing_if = "Option::is_none",
        rename = "input_tokens_details",
        alias = "prompt_tokens_details"
    )]
    pub input_tokens_details: Option<PromptTokenDetails>,
    /// Detailed metrics for reasoning or audio output tokens
    #[serde(
        skip_serializing_if = "Option::is_none",
        rename = "output_tokens_details",
        alias = "completion_tokens_details"
    )]
    pub output_tokens_details: Option<CompletionTokenDetails>,
    /// Any other usage metrics
    #[serde(flatten)]
    pub extra: Unmodeled<HashMap<String, Value>>,
}

/// Token count returned by `POST /v1/responses/input_tokens`.
#[derive(Debug, Clone, Ser, De, Default)]
pub struct InputTokenCountResponse {
    /// Resource discriminator (`response.input_tokens`).
    pub object: String,
    /// Number of input tokens in the request.
    pub input_tokens: u32,
}

/// Detailed prompt token information including caching and audio metrics
#[derive(Debug, Clone, Ser, De, Default)]
pub struct PromptTokenDetails {
    /// Number of tokens served from cache. `None` if the reply leaves it out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cached_tokens: Option<u32>,
    /// Optional audio token count if provided
    #[serde(skip_serializing_if = "Option::is_none")]
    pub audio_tokens: Option<u32>,
    /// Tokens written to the cache, which are billed separately
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cache_write_tokens: Option<u32>,
    /// Cache writes by retention period
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cache_write_tokens_details: Option<CacheWriteTokenDetails>,
    /// Any other input token metrics
    #[serde(flatten)]
    pub extra: Unmodeled<HashMap<String, Value>>,
}

/// Tokens written to the prompt cache, by retention period
#[derive(Debug, Clone, Ser, De, Default, PartialEq, Eq)]
pub struct CacheWriteTokenDetails {
    /// Tokens written with 30-minute retention
    #[serde(default)]
    pub ttl_30m_tokens: u32,
    /// Tokens written with 12-hour retention
    #[serde(default)]
    pub ttl_12h_tokens: u32,
}

/// Detailed completion token information including reasoning metrics
#[derive(Debug, Clone, Ser, De, Default)]
pub struct CompletionTokenDetails {
    /// Number of reasoning tokens generated by the model
    #[serde(default)]
    pub reasoning_tokens: u32,
    /// Accepted prediction tokens for reasoning models
    #[serde(default)]
    pub accepted_prediction_tokens: u32,
    /// Rejected prediction tokens for reasoning models
    #[serde(default)]
    pub rejected_prediction_tokens: u32,
    /// Optional audio token count if provided
    #[serde(skip_serializing_if = "Option::is_none")]
    pub audio_tokens: Option<u32>,
    /// Any other output token metrics
    #[serde(flatten)]
    pub extra: Unmodeled<HashMap<String, Value>>,
}

/// Primary response object returned by the OpenAI Responses API
#[derive(Debug, Clone, Ser, De, Default)]
pub struct ResponseObject {
    /// Unique identifier for the response
    pub id: String,
    /// Object type – should always be "response"
    pub object: String,
    /// Unix timestamp indicating when the response was created
    #[serde(
        default,
        deserialize_with = "response_details::deserialize_unix_seconds"
    )]
    pub created_at: u64,
    /// Current processing status of the response
    #[serde(default)]
    pub status: ResponseStatus,
    /// Model used to generate the response
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// Error details when the response failed
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<ResponseError>,
    /// List of generated output items (messages, tool calls, reasoning traces, ...)
    #[serde(default)]
    pub output: Vec<ResponseItem>,
    /// Aggregated token usage metrics
    #[serde(skip_serializing_if = "Option::is_none")]
    pub usage: Option<ResponseUsage>,
    /// Convenience field aggregated by the platform for plain text responses
    #[serde(skip_serializing_if = "Option::is_none")]
    pub output_text: Option<String>,
    /// Optional metadata supplied when the response was created
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metadata: Option<HashMap<String, Value>>,
    /// Any additional fields returned by the service that we do not explicitly model
    #[serde(flatten)]
    pub extra: Unmodeled<HashMap<String, Value>>,
}

impl ResponseObject {
    /// Collect the text of the assistant's messages into a single string.
    ///
    /// A refusal is not part of it, and neither is the model's reasoning.
    #[must_use]
    pub fn output_text(&self) -> String {
        if let Some(text) = &self.output_text {
            return text.clone();
        }

        self.message_texts().collect()
    }

    /// Text fragments of the assistant's messages. Other items hold text too, such as the
    /// model's reasoning, or the user's messages in compacted context.
    fn message_texts(&self) -> impl Iterator<Item = String> + '_ {
        self.output
            .iter()
            .filter(|item| item.is_assistant_message())
            .flat_map(ResponseItem::text_fragments)
    }

    /// Convenience accessor for the first assistant text output in the response
    #[must_use]
    pub fn first_text(&self) -> Option<String> {
        self.message_texts().next()
    }

    /// Why the model declined to answer, if it did. The response can be completed then.
    #[must_use]
    pub fn refusal(&self) -> Option<String> {
        let parts = self.output.iter().flat_map(|item| &item.content);
        let refusal: String = parts
            .filter(|part| part.part_type == "refusal")
            .filter_map(|part| part.extra.get("refusal")?.as_str())
            .collect();
        (!refusal.is_empty()).then_some(refusal)
    }

    /// Whether a message of the assistant was cut off or isn't finished. The status of the
    /// response doesn't tell, so check this too before you use the text or run a tool call.
    #[must_use]
    pub fn has_partial_message(&self) -> bool {
        let mut messages = self.output.iter().filter(|m| m.is_assistant_message());
        messages.any(is_cut_off)
    }

    /// Whether the response completed successfully. One of its messages can still be partial: see
    /// [`has_partial_message`](Self::has_partial_message).
    #[must_use]
    pub fn is_completed(&self) -> bool {
        matches!(self.status, ResponseStatus::Completed)
    }

    /// Whether the response failed with an error
    #[must_use]
    pub fn is_failed(&self) -> bool {
        matches!(self.status, ResponseStatus::Failed)
    }
}

/// Generic output or input item that is part of a response payload.
///
/// A role that [`MessageRole`] lacks, such as `tool`, stays in `extra`.
#[derive(Debug, Clone, Ser, De, Default, PartialEq)]
#[serde(from = "response_details::ItemWire")]
pub struct ResponseItem {
    /// Type discriminator for the item (message, tool_call, reasoning, ...)
    #[serde(rename = "type")]
    pub item_type: String,
    /// Unique identifier for the item when available
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// Processing status for streaming items (completed, in_progress, ...)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    /// Role associated with message items
    #[serde(skip_serializing_if = "Option::is_none")]
    pub role: Option<MessageRole>,
    /// Rich content associated with the item
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub content: Vec<ContentPart>,
    /// Additional fields depending on the item type
    #[serde(flatten)]
    pub extra: Unmodeled<HashMap<String, Value>>,
}

impl ResponseItem {
    /// Whether the item is a message of the assistant. Only those hold the text of an answer.
    pub(crate) fn is_assistant_message(&self) -> bool {
        // A role that isn't known is in `extra`.
        let role = self.role.is_none() && !self.extra.contains_key("role");
        self.item_type == "message" && (role || self.role == Some(MessageRole::Assistant))
    }

    /// Extract contiguous text fragments from the item
    pub fn text_fragments(&self) -> Vec<String> {
        self.content
            .iter()
            .filter_map(ContentPart::text_fragment)
            .collect()
    }
}

/// Individual content parts within a response item (text, images, audio, etc.)
#[derive(Debug, Clone, Ser, De, Default, PartialEq)]
pub struct ContentPart {
    /// Content kind as reported by the API (input_text, output_text, input_image, ...)
    #[serde(rename = "type")]
    pub part_type: String,
    /// Text payload for text-based parts
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// Optional annotations associated with text
    #[serde(skip_serializing_if = "Option::is_none")]
    pub annotations: Option<Vec<Annotation>>,
    /// Additional data specific to the content type
    #[serde(flatten)]
    pub extra: Unmodeled<HashMap<String, Value>>,
}

impl ContentPart {
    /// Get the text fragment from this content part
    fn text_fragment(&self) -> Option<String> {
        self.text.clone()
    }
}

/// Annotation metadata attached to text content
#[derive(Debug, Clone, Ser, De, Default, PartialEq)]
pub struct Annotation {
    /// Annotation kind emitted by the service
    #[serde(rename = "type")]
    pub annotation_type: String,
    /// Additional annotation attributes
    #[serde(flatten)]
    pub extra: Unmodeled<HashMap<String, Value>>,
}

// -----------------------------------------------------------------------------
// Request Builder
// -----------------------------------------------------------------------------

/// Supported response input shapes for the Responses API
#[derive(Debug, Clone, Ser, De)]
#[serde(untagged)]
pub enum ResponseInput {
    /// Simple text input
    Text(String),
    /// Conversation-style input messages
    Messages(Vec<Message>),
    /// Pre-built request payload
    Raw(Value),
}

impl Default for ResponseInput {
    fn default() -> Self {
        Self::Text(String::new())
    }
}

impl From<String> for ResponseInput {
    fn from(value: String) -> Self {
        Self::Text(value)
    }
}

impl From<&str> for ResponseInput {
    fn from(value: &str) -> Self {
        Self::Text(value.to_string())
    }
}

impl From<Vec<Message>> for ResponseInput {
    fn from(messages: Vec<Message>) -> Self {
        Self::Messages(messages)
    }
}

impl From<Value> for ResponseInput {
    fn from(value: Value) -> Self {
        Self::Raw(value)
    }
}

/// Instructions can be supplied either as plain text or structured messages
#[derive(Debug, Clone, Ser, De)]
#[serde(untagged)]
pub enum Instructions {
    /// Simple textual instructions
    Text(String),
    /// Structured instruction messages
    Messages(Vec<Message>),
    /// Raw custom payload
    Raw(Value),
}

impl From<String> for Instructions {
    fn from(value: String) -> Self {
        Self::Text(value)
    }
}

impl From<&str> for Instructions {
    fn from(value: &str) -> Self {
        Self::Text(value.to_string())
    }
}

impl From<Vec<Message>> for Instructions {
    fn from(messages: Vec<Message>) -> Self {
        Self::Messages(messages)
    }
}

impl From<Value> for Instructions {
    fn from(value: Value) -> Self {
        Self::Raw(value)
    }
}

/// Desired service tier for serving a response request
#[derive(Debug, Clone, Copy, Ser, De, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum ServiceTier {
    /// Use the project default tier
    #[default]
    Auto,
    /// Standard pricing/performance
    Default,
    /// Flexible processing tier
    Flex,
    /// Priority tier for low latency
    Priority,
    /// Scale tier
    Scale,
    /// Fast tier
    Fast,
    /// Ultrafast tier
    Ultrafast,
}

/// Strategy for handling input that exceeds a model's context window.
#[derive(Debug, Clone, Copy, Ser, De, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Truncation {
    /// Fail when the context window would be exceeded.
    Disabled,
    /// Drop older conversation items to fit the context window.
    Auto,
}

/// Streaming options controlling the SSE payload
#[derive(Debug, Clone, Ser, De, Default)]
pub struct StreamOptions {
    /// Enable or disable stream obfuscation
    #[serde(skip_serializing_if = "Option::is_none")]
    pub include_obfuscation: Option<bool>,
    /// Catch-all for forward compatibility
    #[serde(flatten)]
    pub extra: Unmodeled<HashMap<String, Value>>,
}

/// The conversation that a response belongs to
#[derive(Debug, Clone, Ser, De)]
#[serde(untagged)]
pub enum ConversationReference {
    /// Reference a previously created conversation by ID
    Id(String),
    /// The same reference as an object
    Object(ConversationObject),
}

/// Reference to an existing conversation. Create one, with metadata if you like, through the
/// Conversations API.
#[derive(Debug, Clone, Ser, De)]
pub struct ConversationObject {
    /// ID of the conversation
    pub id: String,
    /// Additional conversation fields
    #[serde(flatten)]
    pub extra: Unmodeled<HashMap<String, Value>>,
}

impl ConversationObject {
    /// Refer to a conversation by its ID
    #[must_use]
    pub fn new(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            extra: Unmodeled::default(),
        }
    }
}

/// Complete request payload builder for the Responses API
#[derive(Debug, Clone, Ser, De, Default)]
pub struct CreateResponseRequest {
    /// Model to use for generating the response
    #[serde(default)]
    pub model: String,
    /// Input supplied to the model
    #[serde(default)]
    pub input: ResponseInput,
    /// Optional instructions supplied with the request
    #[serde(skip_serializing_if = "Option::is_none")]
    pub instructions: Option<Instructions>,
    /// Previous response identifier for multi-turn interactions
    #[serde(skip_serializing_if = "Option::is_none")]
    pub previous_response_id: Option<String>,
    /// Conversation reference used to maintain context server-side
    #[serde(skip_serializing_if = "Option::is_none")]
    pub conversation: Option<ConversationReference>,
    /// Additional fields to include in the response body
    #[serde(skip_serializing_if = "Option::is_none")]
    pub include: Option<Vec<String>>,
    /// Optional metadata map (string key/value pairs)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metadata: Option<HashMap<String, String>>,
    /// Optional safety identifier for policy tracking
    #[serde(skip_serializing_if = "Option::is_none")]
    pub safety_identifier: Option<String>,
    /// Temperature sampling parameter
    #[serde(skip_serializing_if = "Option::is_none")]
    pub temperature: Option<f32>,
    /// Nucleus sampling parameter
    #[serde(skip_serializing_if = "Option::is_none")]
    pub top_p: Option<f32>,
    /// Top log probabilities to return
    #[serde(skip_serializing_if = "Option::is_none")]
    pub top_logprobs: Option<u8>,
    /// Frequency penalty
    #[serde(skip_serializing_if = "Option::is_none")]
    pub frequency_penalty: Option<f32>,
    /// Presence penalty
    #[serde(skip_serializing_if = "Option::is_none")]
    pub presence_penalty: Option<f32>,
    /// Maximum number of output tokens to generate
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_output_tokens: Option<u32>,
    /// Maximum number of tool calls allowed
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_tool_calls: Option<u32>,
    /// Whether to enable streaming
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stream: Option<bool>,
    /// Additional stream configuration options
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stream_options: Option<StreamOptions>,
    /// Prompt template reference
    #[deprecated(
        since = "4.0.0",
        note = "stored prompts ended on 2026-11-30 and the API rejects them; keep prompts in code"
    )]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prompt: Option<PromptTemplate>,
    /// Prompt cache key for cache-aware routing
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prompt_cache_key: Option<String>,
    /// Prompt-cache behavior for GPT-5.6 and later.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prompt_cache_options: Option<PromptCacheOptions>,
    /// Context-window truncation behavior.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub truncation: Option<Truncation>,
    /// Model-owned style preset.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub personality: Option<String>,
    /// Reasoning configuration for advanced models
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reasoning: Option<ReasoningConfig>,
    /// Text configuration for structured outputs
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<TextConfig>,
    /// Tool definitions available to the model
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tools: Option<Vec<Tool>>,
    /// Tool choice configuration
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool_choice: Option<ToolChoice>,
    /// Enhanced tools (web search, file search, MCP, etc.)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub enhanced_tools: Option<Vec<EnhancedTool>>,
    /// Enhanced tool choice configuration. `tool_choice` wins if both are set.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub enhanced_tool_choice: Option<EnhancedToolChoice>,
    /// Whether to allow parallel tool calls
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parallel_tool_calls: Option<bool>,
    /// Service tier selection
    #[serde(skip_serializing_if = "Option::is_none")]
    pub service_tier: Option<ServiceTier>,
    /// Whether to store the response for later retrieval
    #[serde(skip_serializing_if = "Option::is_none")]
    pub store: Option<bool>,
    /// Whether to run the response generation in the background
    #[serde(skip_serializing_if = "Option::is_none")]
    pub background: Option<bool>,
    /// Response format (text, JSON object, JSON schema)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub response_format: Option<ResponseFormat>,
    /// Deprecated user identifier (kept for compatibility)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user: Option<String>,
}

impl CreateResponseRequest {
    /// Create a new response request with simple text input
    pub fn new_text(model: impl Into<String>, input: impl Into<String>) -> Self {
        Self {
            model: model.into(),
            input: ResponseInput::Text(input.into()),
            ..Self::default()
        }
    }

    /// Create a new response request with conversation messages
    pub fn new_messages(model: impl Into<String>, messages: Vec<Message>) -> Self {
        Self {
            model: model.into(),
            input: ResponseInput::Messages(messages),
            ..Self::default()
        }
    }

    /// Attach string instructions to the request
    pub fn with_instructions(mut self, instructions: impl Into<Instructions>) -> Self {
        self.instructions = Some(instructions.into());
        self
    }

    /// Attach a conversation reference by ID. It replaces a previous response, because the API
    /// takes only one of the two.
    #[must_use]
    pub fn with_conversation_id(mut self, conversation_id: impl Into<String>) -> Self {
        self.previous_response_id = None;
        self.conversation = Some(ConversationReference::Id(conversation_id.into()));
        self
    }

    /// Attach a conversation reference as an object. It replaces a previous response, because the
    /// API takes only one of the two.
    #[must_use]
    pub fn with_conversation_object(mut self, conversation: ConversationObject) -> Self {
        self.previous_response_id = None;
        self.conversation = Some(ConversationReference::Object(conversation));
        self
    }

    /// Set the previous response identifier for continuation. It replaces a conversation, because
    /// the API takes only one of the two.
    #[must_use]
    pub fn with_previous_response_id(mut self, response_id: impl Into<String>) -> Self {
        self.conversation = None;
        self.previous_response_id = Some(response_id.into());
        self
    }

    /// Include additional response sections in the payload
    #[must_use]
    pub fn with_include(mut self, include: Vec<String>) -> Self {
        self.include = Some(include);
        self
    }

    /// Set metadata key/value pairs for the response
    #[must_use]
    pub fn with_metadata(mut self, metadata: HashMap<String, String>) -> Self {
        self.metadata = Some(metadata);
        self
    }

    /// Attach a single metadata entry
    #[must_use]
    pub fn with_metadata_entry(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        let metadata = self.metadata.get_or_insert_with(HashMap::new);
        metadata.insert(key.into(), value.into());
        self
    }

    /// Provide a safety identifier for policy tracking
    #[must_use]
    pub fn with_safety_identifier(mut self, identifier: impl Into<String>) -> Self {
        self.safety_identifier = Some(identifier.into());
        self
    }

    /// Enable streaming for the request
    #[must_use]
    pub fn with_streaming(mut self, stream: bool) -> Self {
        self.stream = Some(stream);
        self
    }

    /// Set options of the stream
    #[must_use]
    pub fn with_stream_options(mut self, options: StreamOptions) -> Self {
        self.stream_options = Some(options);
        self
    }

    /// Set the sampling temperature for the response
    #[must_use]
    pub fn with_temperature(mut self, temperature: f32) -> Self {
        self.temperature = Some(temperature);
        self
    }

    /// Set the nucleus sampling parameter
    #[must_use]
    pub fn with_top_p(mut self, top_p: f32) -> Self {
        self.top_p = Some(top_p);
        self
    }

    /// Apply a frequency penalty to discourage repetition
    #[must_use]
    pub fn with_frequency_penalty(mut self, penalty: f32) -> Self {
        self.frequency_penalty = Some(penalty);
        self
    }

    /// Apply a presence penalty to encourage new topics
    #[must_use]
    pub fn with_presence_penalty(mut self, penalty: f32) -> Self {
        self.presence_penalty = Some(penalty);
        self
    }

    /// Limit the number of output tokens generated
    #[must_use]
    pub fn with_max_tokens(mut self, max_tokens: u32) -> Self {
        self.max_output_tokens = Some(max_tokens);
        self
    }

    /// Set the maximum number of tool calls permitted
    #[must_use]
    pub fn with_max_tool_calls(mut self, max_tool_calls: u32) -> Self {
        self.max_tool_calls = Some(max_tool_calls);
        self
    }

    /// Configure tool definitions
    #[must_use]
    pub fn with_tools(mut self, tools: Vec<Tool>) -> Self {
        self.tools = Some(tools);
        self
    }

    /// Configure tool choice preference
    #[must_use]
    pub fn with_tool_choice(mut self, choice: ToolChoice) -> Self {
        self.tool_choice = Some(choice);
        self
    }

    /// Configure enhanced tool array
    #[must_use]
    pub fn with_enhanced_tools(mut self, tools: Vec<EnhancedTool>) -> Self {
        self.enhanced_tools = Some(tools);
        self
    }

    /// Allow the model to make parallel tool calls
    #[must_use]
    pub fn with_parallel_tool_calls(mut self, enabled: bool) -> Self {
        self.parallel_tool_calls = Some(enabled);
        self
    }

    /// Configure enhanced tool choice behaviour
    #[must_use]
    pub fn with_enhanced_tool_choice(mut self, choice: EnhancedToolChoice) -> Self {
        self.enhanced_tool_choice = Some(choice);
        self
    }

    /// Provide a prompt cache key for cache-aware routing
    #[must_use]
    pub fn with_prompt_cache_key(mut self, key: impl Into<String>) -> Self {
        self.prompt_cache_key = Some(key.into());
        self
    }

    /// Configure prompt-cache retention and breakpoint behavior.
    #[must_use]
    pub fn with_prompt_cache_options(mut self, options: PromptCacheOptions) -> Self {
        self.prompt_cache_options = Some(options);
        self
    }

    /// Set the context-window truncation strategy.
    #[must_use]
    pub fn with_truncation(mut self, truncation: Truncation) -> Self {
        self.truncation = Some(truncation);
        self
    }

    /// Set the model-owned personality preset.
    #[must_use]
    pub fn with_personality(mut self, personality: impl Into<String>) -> Self {
        self.personality = Some(personality.into());
        self
    }

    /// Configure the service tier used to process the request
    #[must_use]
    pub fn with_service_tier(mut self, tier: ServiceTier) -> Self {
        self.service_tier = Some(tier);
        self
    }

    /// Control whether the response is persisted by the platform
    #[must_use]
    pub fn with_store(mut self, store: bool) -> Self {
        self.store = Some(store);
        self
    }

    /// Run the request in the background
    #[must_use]
    pub fn with_background(mut self, background: bool) -> Self {
        self.background = Some(background);
        self
    }

    /// Enable JSON mode responses
    #[must_use]
    pub fn with_json_mode(mut self) -> Self {
        self.response_format = Some(ResponseFormat::JsonObject);
        self
    }

    /// Enforce a JSON schema on the response
    #[must_use]
    pub fn with_json_schema(mut self, name: impl Into<String>, schema: Value) -> Self {
        self.response_format = Some(ResponseFormat::JsonSchema {
            json_schema: JsonSchemaSpec {
                name: name.into(),
                description: None,
                schema,
                strict: false,
            },
            strict: false,
        });
        self
    }

    /// Enforce a strict JSON schema on the response
    #[must_use]
    pub fn with_strict_json_schema(mut self, name: impl Into<String>, schema: Value) -> Self {
        self.response_format = Some(ResponseFormat::JsonSchema {
            json_schema: JsonSchemaSpec {
                name: name.into(),
                description: None,
                schema,
                strict: true,
            },
            strict: true,
        });
        self
    }

    /// Configure the response schema using the schema builder helper
    #[must_use]
    pub fn with_schema_builder(mut self, name: impl Into<String>, builder: SchemaBuilder) -> Self {
        let schema = builder.build();
        self.response_format = Some(ResponseFormat::JsonSchema {
            json_schema: JsonSchemaSpec {
                name: name.into(),
                description: None,
                schema: schema.to_value(),
                strict: false,
            },
            strict: false,
        });
        self
    }

    /// Convert the request into a JSON payload for transmission
    pub fn to_payload(&self) -> serde_json::Result<Value> {
        let mut payload = Map::new();
        payload.insert("model".into(), Value::String(self.model.clone()));

        self.add_input_to_payload(&mut payload)?;
        self.add_instructions_to_payload(&mut payload)?;
        self.add_context_fields_to_payload(&mut payload)?;
        self.add_generation_params_to_payload(&mut payload);
        self.add_tools_to_payload(&mut payload)?;
        self.add_optional_fields_to_payload(&mut payload)?;

        Ok(Value::Object(payload))
    }

    /// Add the input field to the payload based on the input type
    fn add_input_to_payload(&self, payload: &mut Map<String, Value>) -> serde_json::Result<()> {
        match &self.input {
            ResponseInput::Text(text) => {
                payload.insert("input".into(), Value::String(text.clone()));
            }
            ResponseInput::Messages(messages) => {
                payload.insert(
                    "input".into(),
                    Value::Array(convert_messages_to_input(messages)?),
                );
            }
            ResponseInput::Raw(value) => {
                payload.insert("input".into(), value.clone());
            }
        }
        Ok(())
    }

    /// Add the instructions field to the payload if present
    fn add_instructions_to_payload(
        &self,
        payload: &mut Map<String, Value>,
    ) -> serde_json::Result<()> {
        if let Some(instructions) = &self.instructions {
            let value = match instructions {
                Instructions::Text(text) => Value::String(text.clone()),
                Instructions::Messages(messages) => {
                    Value::Array(convert_messages_to_input(messages)?)
                }
                Instructions::Raw(value) => value.clone(),
            };
            payload.insert("instructions".into(), value);
        }
        Ok(())
    }

    /// Add context-related fields to the payload (conversation, metadata, etc.)
    fn add_context_fields_to_payload(
        &self,
        payload: &mut Map<String, Value>,
    ) -> serde_json::Result<()> {
        if let Some(previous) = &self.previous_response_id {
            payload.insert(
                "previous_response_id".into(),
                Value::String(previous.clone()),
            );
        }

        if let Some(conversation) = &self.conversation {
            payload.insert("conversation".into(), serde_json::to_value(conversation)?);
        }

        if let Some(include) = &self.include {
            payload.insert("include".into(), serde_json::to_value(include)?);
        }

        if let Some(metadata) = &self.metadata {
            payload.insert("metadata".into(), serde_json::to_value(metadata)?);
        }

        if let Some(identifier) = &self.safety_identifier {
            payload.insert(
                "safety_identifier".into(),
                Value::String(identifier.clone()),
            );
        }
        Ok(())
    }

    /// Add generation parameters to the payload (temperature, penalties, etc.)
    fn add_generation_params_to_payload(&self, payload: &mut Map<String, Value>) {
        if let Some(temp) = self.temperature {
            payload.insert("temperature".into(), decimal(temp));
        }

        if let Some(top_p) = self.top_p {
            payload.insert("top_p".into(), decimal(top_p));
        }

        if let Some(top_logprobs) = self.top_logprobs {
            payload.insert("top_logprobs".into(), json!(top_logprobs));
        }

        if let Some(freq_penalty) = self.frequency_penalty {
            payload.insert("frequency_penalty".into(), decimal(freq_penalty));
        }

        if let Some(pres_penalty) = self.presence_penalty {
            payload.insert("presence_penalty".into(), decimal(pres_penalty));
        }

        if let Some(max_tokens) = self.max_output_tokens {
            payload.insert("max_output_tokens".into(), json!(max_tokens));
        }

        if let Some(max_tool_calls) = self.max_tool_calls {
            payload.insert("max_tool_calls".into(), json!(max_tool_calls));
        }
    }

    /// Add tools and tool choice configuration to the payload
    fn add_tools_to_payload(&self, payload: &mut Map<String, Value>) -> serde_json::Result<()> {
        let mut tools: Vec<Value> = Vec::new();
        if let Some(tool_list) = &self.tools {
            for tool in tool_list {
                tools.push(convert_request_tool(tool)?);
            }
        }
        if let Some(enhanced_list) = &self.enhanced_tools {
            for tool in enhanced_list {
                tools.push(convert_enhanced_request_tool(tool)?);
            }
        }
        if !tools.is_empty() {
            payload.insert("tools".into(), Value::Array(tools));
        }

        if let Some(choice) = &self.tool_choice {
            payload.insert(
                "tool_choice".into(),
                convert_tool_choice(choice, payload.get("tools"))?,
            );
        } else if let Some(choice) = &self.enhanced_tool_choice {
            payload.insert("tool_choice".into(), convert_enhanced_tool_choice(choice)?);
        }

        if let Some(parallel) = self.parallel_tool_calls {
            payload.insert("parallel_tool_calls".into(), json!(parallel));
        }
        Ok(())
    }

    /// Add remaining optional fields to the payload
    #[allow(deprecated)] // `prompt` is sent until the field is removed.
    fn add_optional_fields_to_payload(
        &self,
        payload: &mut Map<String, Value>,
    ) -> serde_json::Result<()> {
        insert_optional(payload, "stream", self.stream.as_ref())?;
        insert_optional(payload, "stream_options", self.stream_options.as_ref())?;
        insert_optional(payload, "prompt", self.prompt.as_ref())?;
        insert_optional(payload, "prompt_cache_key", self.prompt_cache_key.as_ref())?;
        insert_optional(
            payload,
            "prompt_cache_options",
            self.prompt_cache_options.as_ref(),
        )?;
        insert_optional(payload, "truncation", self.truncation.as_ref())?;
        insert_optional(payload, "personality", self.personality.as_ref())?;
        insert_optional(payload, "reasoning", self.reasoning.as_ref())?;
        insert_optional(payload, "text", self.text.as_ref())?;
        insert_optional(payload, "service_tier", self.service_tier.as_ref())?;
        insert_optional(payload, "store", self.store.as_ref())?;
        insert_optional(payload, "background", self.background.as_ref())?;

        if let Some(format) = &self.response_format {
            let value = serialize_response_format(format);
            let text = payload.entry("text").or_insert_with(|| json!({}));
            if let Some(text) = text.as_object_mut() {
                text.insert("format".into(), value);
            }
        }

        insert_optional(payload, "user", self.user.as_ref())?;
        Ok(())
    }
}

/// Encode an `f32` with the digits it was written with, which widening to `f64` changes
/// from 0.7 to 0.699999988079071.
pub(crate) fn decimal(value: f32) -> Value {
    json!(
        value
            .to_string()
            .parse::<f64>()
            .unwrap_or_else(|_| f64::from(value))
    )
}

/// Insert an optional request field without serializing unrelated input payloads.
fn insert_optional<T: Serialize>(
    payload: &mut Map<String, Value>,
    key: &str,
    value: Option<&T>,
) -> serde_json::Result<()> {
    if let Some(value) = value {
        payload.insert(key.into(), serde_json::to_value(value)?);
    }
    Ok(())
}

/// Convert an array of messages into the v1/responses input format
fn convert_messages_to_input(messages: &[Message]) -> serde_json::Result<Vec<Value>> {
    messages.iter().map(message_to_input_item).collect()
}

/// Convert a single message to a JSON value for the v1/responses API
fn message_to_input_item(message: &Message) -> serde_json::Result<Value> {
    let mut item = Map::new();
    item.insert("type".into(), Value::String("message".to_string()));
    item.insert(
        "role".into(),
        Value::String(message_role_as_str(&message.role).to_string()),
    );
    item.insert(
        "content".into(),
        Value::Array(convert_message_content(&message.role, &message.content)?),
    );
    Ok(Value::Object(item))
}

/// Convert message content into the input format for the v1/responses API
fn convert_message_content(
    role: &MessageRole,
    content: &MessageContentInput,
) -> serde_json::Result<Vec<Value>> {
    match content {
        MessageContentInput::Text(text) => Ok(vec![json!({
            "type": text_part_type_for_role(role),
            "text": text
        })]),
        MessageContentInput::Array(contents) => contents
            .iter()
            .map(|part| match part {
                MessageContent::Text { text } => Ok(json!({
                    "type": text_part_type_for_role(role),
                    "text": text
                })),
                MessageContent::Image { image_url } => {
                    let mut image = Map::new();
                    image.insert("type".into(), Value::String("input_image".to_string()));
                    image.insert("image_url".into(), Value::String(image_url.url.clone()));
                    if let Some(detail) = &image_url.detail {
                        image.insert(
                            "detail".into(),
                            Value::String(image_detail_to_str(detail).to_string()),
                        );
                    }
                    Ok(Value::Object(image))
                }
            })
            .collect(),
    }
}

/// Convert a MessageRole enum to its string representation
fn message_role_as_str(role: &MessageRole) -> &'static str {
    match role {
        MessageRole::Developer => "developer",
        MessageRole::System => "system",
        MessageRole::User => "user",
        MessageRole::Assistant => "assistant",
    }
}

/// Select the appropriate text content type for a given role
fn text_part_type_for_role(role: &MessageRole) -> &'static str {
    match role {
        MessageRole::Assistant => "output_text",
        _ => "input_text",
    }
}

/// Convert an ImageDetail enum to its string representation
fn image_detail_to_str(detail: &ImageDetail) -> &'static str {
    match detail {
        ImageDetail::Auto => "auto",
        ImageDetail::Low => "low",
        ImageDetail::High => "high",
    }
}

/// Serialize a ResponseFormat enum into its JSON representation
fn serialize_response_format(format: &ResponseFormat) -> Value {
    match format {
        ResponseFormat::Text => json!({"type":"text"}),
        ResponseFormat::JsonObject => json!({"type":"json_object"}),
        ResponseFormat::JsonSchema {
            json_schema,
            strict,
        } => {
            let mut value = json!({"type":"json_schema", "name":json_schema.name,
                "schema":json_schema.schema, "strict":json_schema.strict || *strict});
            if let Some(description) = &json_schema.description {
                value["description"] = json!(description);
            }
            value
        }
    }
}

/// Ensure common metadata fields for function-style tools are present
fn ensure_function_metadata(
    map: &mut Map<String, Value>,
    name: &str,
    description: &str,
    parameters: &Value,
    strict: Option<bool>,
) {
    if !map.contains_key("name") {
        map.insert("name".into(), Value::String(name.to_string()));
    }
    if !map.contains_key("description") {
        map.insert("description".into(), Value::String(description.to_string()));
    }
    if !map.contains_key("parameters") {
        map.insert("parameters".into(), parameters.clone());
    }
    if let Some(strict) = strict
        && !map.contains_key("strict")
    {
        map.insert("strict".into(), Value::Bool(strict));
    }
}

/// Convert a legacy Tool definition into the Responses API payload shape
fn convert_request_tool(tool: &Tool) -> serde_json::Result<Value> {
    let mut value = serde_json::to_value(tool)?;
    if let Value::Object(ref mut map) = value {
        match tool {
            Tool::Function { function } => {
                ensure_function_metadata(
                    map,
                    &function.name,
                    &function.description,
                    &function.parameters,
                    function.strict,
                );
                map.remove("function");
            }
            Tool::Custom { custom_tool } => return convert_custom_tool(custom_tool),
        }
    }
    Ok(value)
}

/// Convert an enhanced tool definition into the Responses API payload shape
fn convert_enhanced_request_tool(tool: &EnhancedTool) -> serde_json::Result<Value> {
    serde_json::to_value(tool)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::functions::{FunctionTool, Tool, ToolChoice};
    use crate::models::responses::ResponseRequest as LegacyResponseRequest;
    use crate::models::tools::{EnhancedTool, EnhancedToolChoice};
    use crate::schema::SchemaBuilder;

    use serde_json::json;

    #[test]
    fn converts_legacy_text_request() {
        let legacy = LegacyResponseRequest::new_text("gpt-test", "Hello world")
            .with_temperature(0.7)
            .with_max_tokens(256)
            .with_instructions("Be helpful");

        let modern = from_legacy_request(&legacy);
        assert_eq!(modern.model, "gpt-test");
        match modern.input {
            ResponseInput::Text(ref text) => assert_eq!(text, "Hello world"),
            _ => panic!("expected text input"),
        }
        assert_eq!(modern.temperature, Some(0.7));
        assert_eq!(modern.max_output_tokens, Some(256));
        assert!(
            matches!(modern.instructions, Some(Instructions::Text(ref s)) if s == "Be helpful")
        );
    }

    #[test]
    fn gpt5_legacy_request_disables_streaming() {
        let legacy =
            LegacyResponseRequest::new_text("gpt-5.0-mini", "Hello world").with_streaming(true);

        let modern = from_legacy_request(&legacy);
        assert_eq!(modern.stream, Some(false));
    }

    #[test]
    fn converts_response_object_to_legacy() {
        let response = ResponseObject {
            id: "resp_123".to_string(),
            object: "response".to_string(),
            created_at: 42,
            status: ResponseStatus::Completed,
            model: Some("gpt-test".to_string()),
            output: vec![ResponseItem {
                item_type: "message".to_string(),
                id: Some("msg_1".to_string()),
                status: Some("completed".to_string()),
                role: Some(MessageRole::Assistant),
                content: vec![ContentPart {
                    part_type: "output_text".to_string(),
                    text: Some("Hi there".to_string()),
                    annotations: None,
                    extra: Unmodeled::default(),
                }],
                extra: Unmodeled::default(),
            }],
            usage: Some(ResponseUsage {
                input_tokens: 12,
                output_tokens: 4,
                total_tokens: 16,
                input_tokens_details: Some(PromptTokenDetails {
                    cached_tokens: Some(2),
                    ..PromptTokenDetails::default()
                }),
                output_tokens_details: Some(CompletionTokenDetails {
                    reasoning_tokens: 1,
                    ..CompletionTokenDetails::default()
                }),
                ..ResponseUsage::default()
            }),
            ..ResponseObject::default()
        };

        let legacy = to_legacy_response(&response);
        assert_eq!(legacy.id.as_deref(), Some("resp_123"));
        assert_eq!(legacy.model, "gpt-test");
        assert_eq!(legacy.choices.len(), 1);
        assert_eq!(legacy.output_text(), "Hi there");
        let usage = legacy.usage.expect("usage");
        assert_eq!(usage.prompt_tokens, 12);
        assert_eq!(usage.completion_tokens, 4);
        assert_eq!(usage.total_tokens, 16);
        assert_eq!(
            usage
                .prompt_tokens_details
                .as_ref()
                .and_then(|details| details.cached_tokens),
            Some(2)
        );
    }

    #[test]
    fn converts_tool_only_response_to_legacy_with_calls() {
        let mut tool_call_extra = HashMap::new();
        tool_call_extra.insert(
            "tool_call".to_string(),
            json!({
                "id": "call_abc",
                "type": "function",
                "function": {
                    "name": "get_weather",
                    "arguments": "{\"location\":\"Paris\"}"
                }
            }),
        );

        let tool_call_item = ResponseItem {
            item_type: "tool_call".to_string(),
            id: None,
            status: Some("completed".to_string()),
            role: None,
            content: Vec::new(),
            extra: tool_call_extra.into(),
        };

        let mut function_call_extra = HashMap::new();
        function_call_extra.insert(
            "function_call".to_string(),
            json!({
                "call_id": "call_xyz",
                "function": {
                    "name": "lookup",
                    "arguments": "{\"query\":\"manual\"}"
                }
            }),
        );

        let function_call_item = ResponseItem {
            item_type: "function_call".to_string(),
            id: None,
            status: Some("completed".to_string()),
            role: None,
            content: Vec::new(),
            extra: function_call_extra.into(),
        };

        let response = ResponseObject {
            id: "resp_tool".to_string(),
            object: "response".to_string(),
            created_at: 100,
            status: ResponseStatus::Completed,
            output: vec![tool_call_item, function_call_item],
            ..ResponseObject::default()
        };

        let legacy = to_legacy_response(&response);
        let choice = legacy.choices.first().expect("choice");

        assert!(choice.message.content.is_none());
        assert_eq!(choice.finish_reason.as_deref(), Some("tool_calls"));

        let tool_calls = choice.message.tool_calls.as_ref().expect("tool_calls");
        assert_eq!(tool_calls.len(), 2);

        let call_ids: Vec<&str> = tool_calls.iter().map(|call| call.id.as_str()).collect();
        assert!(call_ids.contains(&"call_abc"));
        assert!(call_ids.contains(&"call_xyz"));

        let weather_call = tool_calls
            .iter()
            .find(|call| call.name == "get_weather")
            .expect("weather call");
        assert_eq!(weather_call.arguments, json!({"location": "Paris"}));

        let lookup_call = tool_calls
            .iter()
            .find(|call| call.name == "lookup")
            .expect("lookup call");
        assert_eq!(lookup_call.arguments, json!({"query": "manual"}));

        let function_calls = choice
            .message
            .function_calls
            .as_ref()
            .expect("function calls");
        assert_eq!(function_calls.len(), 2);

        let lookup = function_calls
            .iter()
            .find(|call| call.name == "lookup")
            .expect("lookup function");
        assert_eq!(lookup.call_id, "call_xyz");
        let parsed_arguments: serde_json::Value =
            serde_json::from_str(&lookup.arguments).expect("json");
        assert_eq!(parsed_arguments, json!({"query": "manual"}));
    }

    #[test]
    fn request_to_payload_includes_optional_fields() {
        let mut metadata = HashMap::new();
        metadata.insert("category".into(), "demo".into());

        let mut request = CreateResponseRequest::new_text("gpt-test", "payload check")
            .with_instructions(Instructions::Text("Follow guidelines".into()))
            .with_conversation_id("conv_123")
            .with_include(vec!["output".into()])
            .with_metadata(metadata)
            .with_safety_identifier("user-42")
            .with_temperature(0.5)
            .with_top_p(0.9)
            .with_frequency_penalty(0.1)
            .with_presence_penalty(0.2)
            .with_max_tokens(512)
            .with_parallel_tool_calls(true)
            .with_prompt_cache_key("cache-key")
            .with_service_tier(ServiceTier::Flex)
            .with_store(false)
            .with_background(true)
            .with_json_mode();

        let schema_value = SchemaBuilder::object()
            .property("name", SchemaBuilder::string())
            .build()
            .to_value();
        request = request.with_json_schema("UserObject", schema_value);

        let payload = request.to_payload().expect("payload");
        let map = payload.as_object().expect("map");
        assert_eq!(map["model"], Value::String("gpt-test".into()));
        let temperature = map["temperature"].as_f64().unwrap();
        assert!((temperature - 0.5).abs() < 1e-6);
        let top_p = map["top_p"].as_f64().unwrap();
        assert!((top_p - 0.9).abs() < 1e-6);
        assert_eq!(map["max_output_tokens"], Value::from(512));
        assert_eq!(map["service_tier"], Value::String("flex".into()));
        assert_eq!(map["store"], Value::Bool(false));
        assert_eq!(map["background"], Value::Bool(true));
        assert_eq!(map["prompt_cache_key"], Value::String("cache-key".into()));
        assert!(map["text"].get("format").is_some());
        assert!(!map.contains_key("response_format"));
        assert!(map.contains_key("include"));
        assert!(map.contains_key("metadata"));
    }

    #[test]
    fn message_input_conversion_supports_multimodal() {
        let messages = vec![Message {
            role: MessageRole::User,
            content: MessageContentInput::Array(vec![
                MessageContent::text("Hello"),
                MessageContent::image_url_with_detail(
                    "https://example.com/cat.png",
                    ImageDetail::High,
                ),
            ]),
        }];
        let request = CreateResponseRequest::new_messages("gpt", messages);
        let payload = request.to_payload().unwrap();
        dbg!(&payload);
        let input_array = payload
            .get("input")
            .and_then(|v| v.as_array())
            .expect("array");
        assert_eq!(input_array.len(), 1);
        let content = input_array[0]
            .get("content")
            .and_then(|v| v.as_array())
            .expect("content array");
        assert_eq!(content.len(), 2);
        assert_eq!(content[0]["type"], Value::String("input_text".into()));
        assert_eq!(content[1]["detail"], Value::String("high".into()));
    }

    #[test]
    fn builder_serializes_tools_and_stream_options() {
        let function_tool = Tool::Function {
            function: FunctionTool::new("test_fn", "does testing", json!({})),
        };

        let stream_options = StreamOptions {
            include_obfuscation: Some(false),
            ..Default::default()
        };

        let messages = vec![Message {
            role: MessageRole::Developer,
            content: MessageContentInput::Text("Follow spec".into()),
        }];

        let builder = SchemaBuilder::object();

        let mut request = CreateResponseRequest::new_messages("gpt-tool", messages)
            .with_previous_response_id("resp_prev")
            .with_conversation_object(ConversationObject::new("conv_42"))
            .with_tools(vec![function_tool])
            .with_enhanced_tools(vec![EnhancedTool::WebSearchPreview])
            .with_tool_choice(ToolChoice::Required)
            .with_enhanced_tool_choice(EnhancedToolChoice::Required)
            .with_metadata_entry("env", "test")
            .with_max_tool_calls(2)
            .with_streaming(true)
            .with_temperature(0.2)
            .with_top_p(0.8)
            .with_schema_builder("Demo", builder)
            .with_prompt_cache_key("builder-cache");

        request.stream_options = Some(stream_options.clone());

        let payload = request.to_payload().unwrap();
        let map = payload.as_object().expect("payload map");
        // The API takes only one of the two, so the last one set counts.
        assert!(!map.contains_key("previous_response_id"));
        let again = request.clone().with_previous_response_id("resp_prev");
        let again = again.to_payload().unwrap();
        assert_eq!(again["previous_response_id"], "resp_prev");
        assert!(again.get("conversation").is_none());
        let tools = map["tools"].as_array().unwrap();
        assert_eq!(tools.len(), 2);
        assert_eq!(tools[0]["name"], Value::String("test_fn".into()));
        assert_eq!(
            tools[0]["description"],
            Value::String("does testing".into())
        );
        assert_eq!(tools[1], json!({"type":"web_search_preview"}));
        assert!(map.contains_key("tool_choice"));
        let stream_map = map["stream_options"].as_object().unwrap();
        assert_eq!(stream_map["include_obfuscation"], false);
        assert_eq!(map["conversation"], json!({"id": "conv_42"}));
        assert!(map["metadata"].as_object().unwrap().get("env").is_some());
    }

    #[test]
    fn from_legacy_request_converts_messages_and_tools() {
        let mut legacy = LegacyResponseRequest::new_messages(
            "gpt-legacy",
            vec![Message::user("Hello"), Message::assistant("World")],
        );
        legacy.previous_response_id = Some("resp_1".into());
        legacy.prompt_cache_key = Some("cache".into());
        legacy.tools = Some(vec![Tool::Function {
            function: FunctionTool::new("fn", "desc", json!({"type":"object"})),
        }]);
        legacy.parallel_tool_calls = Some(false);
        legacy.enhanced_tools = Some(vec![EnhancedTool::WebSearchPreview]);
        legacy.enhanced_tool_choice = Some(EnhancedToolChoice::Required);
        legacy.response_format = Some(ResponseFormat::JsonObject);
        legacy.instructions = Some("Prompt instruction".into());

        let modern = from_legacy_request(&legacy);
        assert_eq!(modern.previous_response_id.as_deref(), Some("resp_1"));
        assert_eq!(modern.prompt_cache_key.as_deref(), Some("cache"));
        assert_eq!(modern.tools.as_ref().unwrap().len(), 1);
        assert_eq!(modern.enhanced_tools.as_ref().unwrap().len(), 1);
        assert!(matches!(
            modern.enhanced_tool_choice,
            Some(EnhancedToolChoice::Required)
        ));
        assert_eq!(modern.stream, None);
        assert!(matches!(modern.instructions, Some(Instructions::Text(_))));
    }

    #[test]
    fn response_object_helpers_cover_branches() {
        let item = ResponseItem {
            item_type: "message".into(),
            id: Some("msg".into()),
            status: Some("completed".into()),
            role: Some(MessageRole::Assistant),
            content: vec![ContentPart {
                part_type: "output_text".into(),
                text: Some("Hello".into()),
                annotations: None,
                extra: Unmodeled::default(),
            }],
            extra: Unmodeled::default(),
        };

        let response = ResponseObject {
            id: "resp".into(),
            object: "response".into(),
            created_at: 0,
            status: ResponseStatus::Completed,
            output: vec![item.clone()],
            usage: None,
            metadata: None,
            output_text: None,
            model: Some("gpt".into()),
            error: None,
            extra: Unmodeled::default(),
        };

        assert_eq!(response.first_text(), Some("Hello".into()));
        assert!(response.is_completed());
        assert!(!response.is_failed());
        assert_eq!(response.output_text(), "Hello");

        let fragments = item.text_fragments();
        assert_eq!(fragments, vec!["Hello".to_string()]);
    }

    #[test]
    fn ensure_function_metadata_sets_strict() {
        let mut map = Map::new();
        map.insert("type".into(), json!("function"));
        ensure_function_metadata(
            &mut map,
            "test_fn",
            "desc",
            &json!({"type": "object"}),
            Some(true),
        );
        assert_eq!(map.get("strict"), Some(&json!(true)));
        assert_eq!(map.get("name"), Some(&json!("test_fn")));
    }

    #[test]
    fn ensure_function_metadata_skips_strict_when_none() {
        let mut map = Map::new();
        ensure_function_metadata(&mut map, "fn", "desc", &json!({}), None);
        assert!(!map.contains_key("strict"));
        assert_eq!(map.get("name"), Some(&json!("fn")));
    }
}
