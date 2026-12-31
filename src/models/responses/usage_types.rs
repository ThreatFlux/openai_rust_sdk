use crate::{De, Ser};
use serde::{self, Deserialize, Serialize};
use std::collections::HashMap;

/// Usage statistics for the response
#[derive(Debug, Clone, Ser, De)]
pub struct Usage {
    /// Number of tokens in the prompt
    #[serde(default)]
    pub prompt_tokens: u32,
    /// Number of tokens in the completion
    #[serde(default)]
    pub completion_tokens: u32,
    /// Total number of tokens used
    #[serde(default)]
    pub total_tokens: u32,
    /// Detailed prompt token information including caching
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prompt_tokens_details: Option<PromptTokenDetails>,
    /// Detailed completion token information
    #[serde(skip_serializing_if = "Option::is_none")]
    pub completion_tokens_details: Option<CompletionTokenDetails>,
}

/// Detailed prompt token information including caching
#[derive(Debug, Clone, Ser, De)]
pub struct PromptTokenDetails {
    /// Number of cached tokens used from prompt cache. `None` if the reply leaves it out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cached_tokens: Option<u32>,
    /// Audio tokens if applicable
    #[serde(skip_serializing_if = "Option::is_none")]
    pub audio_tokens: Option<u32>,
}

/// Detailed completion token information
#[derive(Debug, Clone, Ser, De)]
pub struct CompletionTokenDetails {
    /// Reasoning tokens used (for models with reasoning capabilities)
    #[serde(default)]
    pub reasoning_tokens: u32,
    /// Accepted prediction tokens
    #[serde(default)]
    pub accepted_prediction_tokens: u32,
    /// Rejected prediction tokens
    #[serde(default)]
    pub rejected_prediction_tokens: u32,
    /// Audio tokens if applicable
    #[serde(skip_serializing_if = "Option::is_none")]
    pub audio_tokens: Option<u32>,
}

/// Prompt template with variables for reusable prompts
#[derive(Debug, Clone, Ser, De)]
pub struct PromptTemplate {
    /// Unique identifier for the template (e.g., "`pmpt_abc123`")
    pub id: String,
    /// Version of the template (defaults to "current" if not specified)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    /// Variables to substitute in the template
    #[serde(skip_serializing_if = "Option::is_none")]
    pub variables: Option<HashMap<String, PromptVariable>>,
}

/// Variable value for prompt templates
#[derive(Debug, Clone, Ser, De)]
#[serde(untagged)]
pub enum PromptVariable {
    /// String variable
    String(String),
    /// Image input variable
    Image(ImageInput),
    /// File input variable
    File(FileInput),
    /// JSON value for complex data
    Json(serde_json::Value),
}

/// Image input for prompt variables
#[derive(Debug, Clone, Ser, De)]
pub struct ImageInput {
    /// Type indicator
    #[serde(rename = "type")]
    pub input_type: String,
    /// Image URL or base64 data
    pub url: String,
    /// Detail level for image processing
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

/// File input for prompt variables
#[derive(Debug, Clone, Ser, De)]
pub struct FileInput {
    /// Type indicator
    #[serde(rename = "type")]
    pub input_type: String,
    /// File ID
    pub file_id: String,
}

/// Tool call information.
///
/// Decodes from its own fields and from a `tool_calls` entry of a chat completion.
#[derive(Debug, Clone, Ser, De)]
#[serde(from = "ToolCallWire")]
pub struct ToolCall {
    /// Unique identifier for the tool call
    pub id: String,
    /// Name of the tool being called
    pub name: String,
    /// Arguments passed to the tool
    pub arguments: serde_json::Value,
}

/// Wire shapes of [`ToolCall`]
#[derive(De)]
#[serde(untagged)]
enum ToolCallWire {
    /// A function call of a chat completion, whose arguments are JSON in a string
    Function {
        /// ID of the call
        id: String,
        /// Name and arguments
        function: NamedArguments,
    },
    /// A custom tool's call in a chat completion, whose input is text
    Custom {
        /// ID of the call
        id: String,
        /// Name and input
        custom: CustomInput,
    },
    /// The fields of [`ToolCall`]
    Flat {
        /// ID of the call
        id: String,
        /// Name of the tool
        name: String,
        /// Arguments
        arguments: serde_json::Value,
    },
}

/// The function part of a call
#[derive(De)]
struct NamedArguments {
    /// Name of the function
    name: String,
    /// JSON, unless the model made a mistake
    arguments: String,
}

/// The custom tool part of a call
#[derive(De)]
struct CustomInput {
    /// Name of the tool
    name: String,
    /// Text for the tool
    input: String,
}

impl From<ToolCallWire> for ToolCall {
    fn from(wire: ToolCallWire) -> Self {
        let (id, name, arguments) = match wire {
            ToolCallWire::Function { id, function } => {
                let arguments = serde_json::from_str(&function.arguments)
                    .unwrap_or(serde_json::Value::String(function.arguments));
                (id, function.name, arguments)
            }
            ToolCallWire::Custom { id, custom } => (id, custom.name, custom.input.into()),
            ToolCallWire::Flat {
                id,
                name,
                arguments,
            } => (id, name, arguments),
        };
        Self {
            id,
            name,
            arguments,
        }
    }
}

/// Default object type for responses
pub(crate) fn default_object_type() -> String {
    "chat.completion".to_string()
}

/// Default model name for responses
pub(crate) fn default_model() -> String {
    "unknown".to_string()
}
