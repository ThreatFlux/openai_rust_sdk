use crate::models::functions::FunctionCall;
use crate::{De, Ser};
use serde::{self, Deserialize, Serialize};

use super::{
    schema_types::SchemaValidationResult,
    usage_types::{ToolCall, Usage, default_model, default_object_type},
};

/// Output content for a response
#[derive(Debug, Clone, Ser, De)]
pub struct ResponseOutput {
    /// The generated text content
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content: Option<String>,
    /// Why the model refused to answer
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refusal: Option<String>,
    /// Tool calls made by the model
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool_calls: Option<Vec<ToolCall>>,
    /// Function calls made by the model (enhanced format)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub function_calls: Option<Vec<FunctionCall>>,
    /// Structured output data (when using response format enforcement)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub structured_data: Option<serde_json::Value>,
    /// Schema validation result for structured outputs
    #[serde(skip_serializing_if = "Option::is_none")]
    pub schema_validation: Option<SchemaValidationResult>,
}

/// Individual choice in the response
#[derive(Debug, Clone, Ser, De)]
pub struct ResponseChoice {
    /// Index of this choice in the choices array
    pub index: u32,
    /// The generated message content
    pub message: ResponseOutput,
    /// Reason why the generation finished
    pub finish_reason: Option<String>,
}

/// Full response from the API
#[derive(Debug, Clone, Ser, De)]
pub struct ResponseResult {
    /// Unique identifier for the response
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// Object type (usually "response")
    #[serde(default = "default_object_type")]
    pub object: String,
    /// Unix timestamp when the response was created
    #[serde(default)]
    pub created: u64,
    /// Model used to generate the response
    #[serde(default = "default_model")]
    pub model: String,
    /// List of response choices
    #[serde(default)]
    pub choices: Vec<ResponseChoice>,
    /// Token usage statistics
    #[serde(skip_serializing_if = "Option::is_none")]
    pub usage: Option<Usage>,
}

/// Whether an answer with this finish reason is partial.
///
/// A missing reason, or one that this crate doesn't know, must not look like a complete answer.
pub(crate) fn ended_early(finish_reason: Option<&str>) -> bool {
    !matches!(finish_reason, Some("stop" | "tool_calls" | "function_call"))
}

impl ResponseResult {
    /// Get the text output from the first choice
    #[must_use]
    pub fn output_text(&self) -> String {
        self.choices
            .first()
            .and_then(|choice| choice.message.content.clone())
            .unwrap_or_default()
    }

    /// Whether the first choice ended early, for example at a token limit or a content filter,
    /// or has no finish reason.
    ///
    /// Its text and function calls may be partial then. `finish_reason` holds the reason.
    #[must_use]
    pub fn is_incomplete(&self) -> bool {
        let choice = self.choices.first();
        ended_early(choice.and_then(|choice| choice.finish_reason.as_deref()))
    }

    /// Get structured data from the first choice.
    ///
    /// It is there even if it doesn't fit the schema of the request: see
    /// [`has_valid_structured_data`](Self::has_valid_structured_data).
    #[must_use]
    pub fn structured_data(&self) -> Option<&serde_json::Value> {
        self.choices
            .first()
            .and_then(|choice| choice.message.structured_data.as_ref())
    }

    /// Get parsed structured data as a specific type.
    ///
    /// Only the type is checked. Whether the data fits the schema of the request, for example
    /// a minimum, is told by [`has_valid_structured_data`](Self::has_valid_structured_data).
    pub fn parse_structured_data<T>(&self) -> Result<T, serde_json::Error>
    where
        T: serde::de::DeserializeOwned,
    {
        let parsed = if let Some(data) = self.structured_data() {
            serde_json::from_value(data.clone())
        } else {
            // Try parsing from text content if no structured data
            serde_json::from_str(&self.output_text())
        };
        parsed.map_err(crate::error::without_value)
    }

    /// Check if the response has valid structured data
    #[must_use]
    pub fn has_valid_structured_data(&self) -> bool {
        self.choices
            .first()
            .and_then(|choice| choice.message.schema_validation.as_ref())
            .is_some_and(|validation| validation.is_valid)
    }

    /// Get schema validation errors
    #[must_use]
    pub fn schema_validation_errors(&self) -> Vec<String> {
        self.choices
            .first()
            .and_then(|choice| choice.message.schema_validation.as_ref())
            .map(|validation| validation.errors.clone())
            .unwrap_or_default()
    }

    /// Get all text outputs from all choices
    #[must_use]
    pub fn all_outputs(&self) -> Vec<String> {
        self.choices
            .iter()
            .filter_map(|choice| choice.message.content.clone())
            .collect()
    }

    /// Get the number of cached tokens used
    #[must_use]
    pub fn cached_tokens(&self) -> u32 {
        self.usage
            .as_ref()
            .and_then(|u| u.prompt_tokens_details.as_ref())
            .and_then(|details| details.cached_tokens)
            .unwrap_or_default()
    }

    /// Calculate the cache hit rate as a percentage
    #[must_use]
    pub fn cache_hit_rate(&self) -> f32 {
        if let Some(usage) = &self.usage
            && usage.prompt_tokens > 0
        {
            let cached = self.cached_tokens() as f32;
            let total = usage.prompt_tokens as f32;
            return (cached / total) * 100.0;
        }
        0.0
    }

    /// Check if prompt caching was used
    #[must_use]
    pub fn used_cache(&self) -> bool {
        self.cached_tokens() > 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::responses::usage_types::PromptTokenDetails;

    fn response_with_usage(prompt_tokens: u32, cached_tokens: u32) -> ResponseResult {
        ResponseResult {
            id: None,
            object: String::new(),
            created: 0,
            model: String::new(),
            choices: Vec::new(),
            usage: Some(Usage {
                prompt_tokens,
                completion_tokens: 0,
                total_tokens: prompt_tokens,
                prompt_tokens_details: Some(PromptTokenDetails {
                    cached_tokens: Some(cached_tokens),
                    audio_tokens: None,
                }),
                completion_tokens_details: None,
            }),
        }
    }

    #[test]
    fn cache_hit_rate_with_cached_tokens() {
        let resp = response_with_usage(100, 50);
        let rate = resp.cache_hit_rate();
        assert!((rate - 50.0).abs() < 0.01);
    }

    #[test]
    fn cache_hit_rate_zero_when_no_usage() {
        let resp = ResponseResult {
            id: None,
            object: String::new(),
            created: 0,
            model: String::new(),
            choices: Vec::new(),
            usage: None,
        };
        assert_eq!(resp.cache_hit_rate(), 0.0);
    }

    #[test]
    fn cache_hit_rate_zero_when_zero_prompt_tokens() {
        let resp = response_with_usage(0, 0);
        assert_eq!(resp.cache_hit_rate(), 0.0);
    }
}
