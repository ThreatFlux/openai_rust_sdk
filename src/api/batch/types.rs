//! Types and enums for the OpenAI Batch API

use crate::models::wire::open_enum;
use crate::{De, Ser};
use serde::{Deserialize, Serialize};

open_enum! {
    /// Batch status enumeration
    BatchStatus {
        /// The input file is being validated before the batch can begin
        Validating => "validating",
        /// The input file has failed the validation process
        Failed => "failed",
        /// The input file was successfully validated and the batch is currently being run
        InProgress => "in_progress",
        /// The batch has completed and the results are being prepared
        Finalizing => "finalizing",
        /// The batch has been completed and the results are ready
        Completed => "completed",
        /// The batch was not able to be completed within the 24-hour time window
        Expired => "expired",
        /// The batch is being cancelled (may take up to 10 minutes)
        Cancelling => "cancelling",
        /// The batch was cancelled
        Cancelled => "cancelled",
    }
}

open_enum! {
    /// Endpoints whose requests can run in a batch
    BatchEndpoint {
        /// Responses
        Responses => "/v1/responses",
        /// Chat completions
        ChatCompletions => "/v1/chat/completions",
        /// Embeddings, at most 50,000 inputs in one batch
        Embeddings => "/v1/embeddings",
        /// Legacy completions
        Completions => "/v1/completions",
        /// Moderations
        Moderations => "/v1/moderations",
        /// Image generation
        ImageGenerations => "/v1/images/generations",
        /// Image edits
        ImageEdits => "/v1/images/edits",
    }
}

impl From<BatchEndpoint> for String {
    fn from(endpoint: BatchEndpoint) -> Self {
        endpoint.to_string()
    }
}

/// Tokens used by a batch
#[derive(Debug, Clone, PartialEq, Eq, Ser, De)]
pub struct BatchUsage {
    /// Input tokens
    pub input_tokens: u64,
    /// Breakdown of the input tokens
    #[serde(default)]
    pub input_tokens_details: BatchInputTokensDetails,
    /// Output tokens
    pub output_tokens: u64,
    /// Breakdown of the output tokens
    #[serde(default)]
    pub output_tokens_details: BatchOutputTokensDetails,
    /// All tokens
    pub total_tokens: u64,
}

/// Breakdown of a batch's input tokens
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Ser, De)]
pub struct BatchInputTokensDetails {
    /// Tokens read from the prompt cache
    #[serde(default)]
    pub cached_tokens: u64,
}

/// Breakdown of a batch's output tokens
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Ser, De)]
pub struct BatchOutputTokensDetails {
    /// Tokens used for reasoning
    #[serde(default)]
    pub reasoning_tokens: u64,
}

/// Information about a YARA rule extracted from batch results
#[derive(Debug, Clone)]
pub struct YaraRuleInfo {
    /// Custom ID from the batch request
    pub custom_id: String,
    /// The extracted YARA rule content
    pub rule_content: String,
}

impl YaraRuleInfo {
    /// Create a new YARA rule info
    pub fn new(custom_id: String, rule_content: String) -> Self {
        Self {
            custom_id,
            rule_content,
        }
    }
}

/// Request counts for batch processing
#[derive(Debug, Clone, Default, Ser, De)]
pub struct BatchRequestCounts {
    /// Total number of requests in the batch
    pub total: u32,
    /// Number of completed requests
    pub completed: u32,
    /// Number of failed requests
    pub failed: u32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_batch_status_display() {
        assert_eq!(BatchStatus::Validating.to_string(), "validating");
        assert_eq!(BatchStatus::InProgress.to_string(), "in_progress");
        assert_eq!(BatchStatus::Completed.to_string(), "completed");
    }

    #[test]
    fn test_yara_rule_info() {
        let rule_info = YaraRuleInfo::new(
            "test_rule".to_string(),
            "rule TestRule { condition: true }".to_string(),
        );
        assert_eq!(rule_info.custom_id, "test_rule");
        assert!(rule_info.rule_content.contains("TestRule"));
    }
}
