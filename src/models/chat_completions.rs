//! Models of stored chat completions, which were created with `store: true`

use crate::models::shapes::Unmodeled;
use crate::{De, Ser};
use serde_json::{Map, Value};
use std::collections::HashMap;

/// A chat completion as the API stored it
#[derive(Debug, Clone, Ser, De)]
pub struct StoredChatCompletion {
    /// ID of the completion
    pub id: String,
    /// Object type, always `chat.completion`
    pub object: String,
    /// Creation time as a Unix timestamp
    pub created: u64,
    /// Model that answered
    pub model: String,
    /// The answers
    #[serde(default)]
    pub choices: Vec<StoredChatChoice>,
    /// Key-value pairs attached to the completion
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metadata: Option<HashMap<String, String>>,
    /// Token usage
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage: Option<CompletionUsage>,
    /// Service tier that processed the request
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub service_tier: Option<String>,
    /// Backend configuration that answered
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub system_fingerprint: Option<String>,
    /// Fields this SDK doesn't model, such as the request's sampling settings
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

/// One answer of a stored chat completion
#[derive(Debug, Clone, Ser, De)]
pub struct StoredChatChoice {
    /// Position in the list of answers
    pub index: u32,
    /// The assistant's message
    pub message: StoredChatAnswer,
    /// Why the model stopped: `stop`, `length`, `tool_calls`, `content_filter` or `function_call`
    #[serde(default)]
    pub finish_reason: Option<String>,
    /// Log probabilities, if they were asked for
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub logprobs: Option<Value>,
}

/// The assistant's message of a stored chat completion
#[derive(Debug, Clone, Ser, De)]
pub struct StoredChatAnswer {
    /// Author, always `assistant`
    pub role: String,
    /// Text of the message
    #[serde(default)]
    pub content: Option<String>,
    /// Text of a refusal
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refusal: Option<String>,
    /// Tool calls, as received
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_calls: Option<Vec<Value>>,
    /// Fields this SDK doesn't model, such as `annotations` and `audio`
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

/// An input message of a stored chat completion
#[derive(Debug, Clone, Ser, De)]
pub struct StoredChatMessage {
    /// ID of the message
    pub id: String,
    /// Author: `user`, `assistant`, `tool`, `system`, `function` or `developer`
    pub role: String,
    /// Text of the message
    #[serde(default)]
    pub content: Option<String>,
    /// Text, image, audio and file parts, as received
    #[serde(default)]
    pub content_parts: Option<Vec<Value>>,
    /// Name of the author
    #[serde(default)]
    pub name: Option<String>,
    /// Fields this SDK doesn't model
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

/// Token usage of a chat completion or a legacy completion
#[derive(Debug, Clone, Default, Ser, De)]
#[serde(default)]
pub struct CompletionUsage {
    /// Tokens of the prompt
    pub prompt_tokens: u64,
    /// Tokens of the answers
    pub completion_tokens: u64,
    /// All tokens
    pub total_tokens: u64,
    /// Breakdown of the prompt tokens
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prompt_tokens_details: Option<PromptTokenBreakdown>,
    /// Breakdown of the answer tokens
    #[serde(skip_serializing_if = "Option::is_none")]
    pub completion_tokens_details: Option<CompletionTokenBreakdown>,
}

/// Breakdown of prompt tokens. Counts the API leaves out are absent.
#[derive(Debug, Clone, Default, Ser, De)]
#[serde(default)]
pub struct PromptTokenBreakdown {
    /// Tokens read from the prompt cache
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cached_tokens: Option<u64>,
    /// Tokens written to the prompt cache
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cache_write_tokens: Option<u64>,
    /// Text tokens
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text_tokens: Option<u64>,
    /// Image tokens
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image_tokens: Option<u64>,
    /// Audio tokens
    #[serde(skip_serializing_if = "Option::is_none")]
    pub audio_tokens: Option<u64>,
}

/// Breakdown of answer tokens. Counts the API leaves out are absent.
#[derive(Debug, Clone, Default, Ser, De)]
#[serde(default)]
pub struct CompletionTokenBreakdown {
    /// Reasoning tokens
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reasoning_tokens: Option<u64>,
    /// Text tokens
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text_tokens: Option<u64>,
    /// Audio tokens
    #[serde(skip_serializing_if = "Option::is_none")]
    pub audio_tokens: Option<u64>,
    /// Predicted tokens that appear in the answer
    #[serde(skip_serializing_if = "Option::is_none")]
    pub accepted_prediction_tokens: Option<u64>,
    /// Predicted tokens that don't appear in the answer
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rejected_prediction_tokens: Option<u64>,
}
