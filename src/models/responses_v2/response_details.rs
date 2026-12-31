//! Typed access to reply fields that `ResponseObject` keeps in `extra`

use super::{AccessPrograms, ContentPart, MessageRole, ResponseImageOptions};
use super::{ResponseItem, ResponseObject};
use crate::models::shapes::{Unmodeled, string_enum};
use crate::models::wire::{null_as_default, reply};
use crate::{De, Ser};
use serde::de::DeserializeOwned;
use serde_json::Value;
use std::collections::HashMap;

string_enum! {
    /// Why a response ended early.
    pub enum IncompleteReason {
        /// The output token limit was reached
        MaxOutputTokens = "max_output_tokens",
        /// The message limit was reached
        MaxMessages = "max_messages",
        /// The content filter stopped the output
        ContentFilter = "content_filter",
        /// New input arrived over the WebSocket. A successor response may follow.
        Steered = "steered",
        /// The deadline of persistent reasoning passed
        ReasoningDeadlineExceeded = "reasoning_deadline_exceeded",
    }

    /// Why the prompt cache wasn't reused.
    pub enum CacheMissReason {
        /// Another model
        ModelChanged = "model_changed",
        /// Another prompt cache key
        PromptCacheKeyChanged = "prompt_cache_key_changed",
        /// Other tools
        ToolsChanged = "tools_changed",
        /// Another text format
        TextFormatChanged = "text_format_changed",
        /// Another reasoning effort
        ReasoningEffortChanged = "reasoning_effort_changed",
        /// Another verbosity
        VerbosityChanged = "verbosity_changed",
        /// The context was compacted
        ContextCompacted = "context_compacted",
        /// Other input
        InputChanged = "input_changed",
        /// Another service tier
        ServiceTierChanged = "service_tier_changed",
    }

    /// Why a reasoning item was withheld from the model.
    pub enum InputRemovalReason {
        /// It belongs to another organization
        OrganizationMismatch = "organization_mismatch",
        /// It belongs to another end user
        EndUserMismatch = "end_user_mismatch",
        /// Another model produced it
        ModelMismatch = "model_mismatch",
        /// The input before it changed
        PrefixMismatch = "prefix_mismatch",
        /// It belongs to an earlier turn
        TurnBoundary = "turn_boundary",
    }
}

/// How prompt caching compared with the response named in `comparison_response_id`.
#[derive(Debug, Clone, PartialEq, Eq, Ser, De)]
#[serde(tag = "type", rename_all = "snake_case")]
#[non_exhaustive]
pub enum PromptCacheDiagnostics {
    /// The cache was reused only in part or not at all
    CacheMiss {
        /// Why
        reason: CacheMissReason,
        /// Estimated input tokens after the first difference
        cache_missed_tokens: u64,
        /// Tokens of the compared response's reusable prefix
        #[serde(default, skip_serializing_if = "Option::is_none")]
        comparison_reusable_tokens: Option<u64>,
    },
    /// The cache was reused
    CacheHit,
    /// The compared response wasn't found
    ComparisonResponseNotFound,
    /// No diagnostics are available
    Unavailable,
    /// A result this crate doesn't know. `ResponseObject::extra` holds it.
    #[serde(other)]
    Unknown,
}

/// What moderation found in one direction.
#[derive(Debug, Clone, PartialEq, Ser, De)]
#[serde(tag = "type")]
#[non_exhaustive]
pub enum ModerationOutcome {
    /// Moderation ran
    #[serde(rename = "moderation_result")]
    Result {
        /// Model that moderated
        model: String,
        /// Whether any category was flagged
        flagged: bool,
        /// Flag of each category
        #[serde(default)]
        categories: HashMap<String, bool>,
        /// Score of each category
        #[serde(default)]
        category_scores: HashMap<String, f64>,
        /// Kinds of input, `text` or `image`, behind each score
        #[serde(default)]
        category_applied_input_types: HashMap<String, Vec<String>>,
    },
    /// Moderation failed
    #[serde(rename = "error")]
    Error {
        /// Error code
        code: String,
        /// Error message
        message: String,
    },
    /// An outcome this crate doesn't know. `ResponseObject::extra` holds it.
    #[serde(other)]
    Unknown,
}

reply! {
    /// Moderation of a response's input and output.
    ResponseModeration {
        /// Outcome for the input
        input: ModerationOutcome,
        /// Outcome for the output
        output: ModerationOutcome,
    }
}

reply! {
    /// Usage of the image generation tool, separate from the model's own usage.
    ImageGenerationUsage {
        /// Input tokens, text and images
        input_tokens: u64,
        /// Output tokens
        output_tokens: u64,
        /// All tokens
        total_tokens: u64,
        /// Input tokens read from the cache
        #[serde(default, skip_serializing_if = "Option::is_none")]
        cached_tokens: Option<u64>,
    }
}

reply! {
    /// Usage of the web search tool.
    WebSearchToolUsage {
        /// Billable search requests
        num_requests: u64,
    }
}

reply! {
    /// Usage of the hosted tools that ran for a response.
    ResponseToolUsage {
        /// Image generation
        image_gen: ImageGenerationUsage,
        /// Web search
        web_search: WebSearchToolUsage,
    }
}

reply! {
    /// A reasoning input that was withheld from the model.
    InputTransformation {
        /// ID of the reasoning item
        id: String,
        /// What happened to it, always `removed` today
        action: String,
        /// Why
        reason: InputRemovalReason,
    }
}

impl ResponseObject {
    /// Read a reply field that this type keeps in `extra`.
    ///
    /// Returns `None` when the field is missing, `null` or doesn't match `T`.
    #[must_use]
    pub fn extra_field<T: DeserializeOwned>(&self, name: &str) -> Option<T> {
        self.extra
            .get(name)
            .filter(|value| !value.is_null())
            .and_then(|value| T::deserialize(value).ok())
    }

    /// Why the response is incomplete
    #[must_use]
    pub fn incomplete_reason(&self) -> Option<IncompleteReason> {
        let reason = self.extra.get("incomplete_details")?.get("reason")?;
        IncompleteReason::deserialize(reason).ok()
    }

    /// Unix time in seconds when the response completed
    #[must_use]
    pub fn completed_at(&self) -> Option<u64> {
        self.extra.get("completed_at").and_then(unix_seconds)
    }

    /// Conversation that the response belongs to
    #[must_use]
    pub fn conversation_id(&self) -> Option<&str> {
        self.extra.get("conversation")?.get("id")?.as_str()
    }

    /// Service tier that served the response, as the API spells it
    #[must_use]
    pub fn service_tier(&self) -> Option<&str> {
        self.extra.get("service_tier")?.as_str()
    }

    /// Comparison with the response named in `comparison_response_id`
    #[must_use]
    pub fn prompt_cache_diagnostics(&self) -> Option<PromptCacheDiagnostics> {
        self.extra_field("prompt_cache_diagnostics")
    }

    /// Moderation of the input and output, when it was requested
    #[must_use]
    pub fn moderation(&self) -> Option<ResponseModeration> {
        self.extra_field("moderation")
    }

    /// Usage of the hosted tools
    #[must_use]
    pub fn tool_usage(&self) -> Option<ResponseToolUsage> {
        self.extra_field("tool_usage")
    }

    /// Access programs that applied
    #[must_use]
    pub fn access_programs(&self) -> Option<AccessPrograms> {
        self.extra_field("access_programs")
    }

    /// Image options that applied. Repeat them when you replay the history.
    #[must_use]
    pub fn image_options(&self) -> Option<ResponseImageOptions> {
        self.extra_field("image")
    }

    /// Reasoning inputs that were withheld from the model, in input order
    #[must_use]
    pub fn input_transformations(&self) -> Vec<InputTransformation> {
        self.extra_field("input_transformations")
            .unwrap_or_default()
    }
}

/// Read a Unix time that may be written with a fraction
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn unix_seconds(value: &Value) -> Option<u64> {
    value.as_u64().or_else(|| {
        let seconds = value.as_f64()?;
        (seconds >= 0.0).then_some(seconds as u64)
    })
}

/// Decode a Unix time, which the API declares as a number and not as an integer
pub(super) fn deserialize_unix_seconds<'de, D>(deserializer: D) -> Result<u64, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let value = <Value as serde::Deserialize>::deserialize(deserializer)?;
    unix_seconds(&value).ok_or_else(|| {
        serde::de::Error::custom(format!("expected a Unix time in seconds, got {value}"))
    })
}

/// Wire shape of [`ResponseItem`], with any role
#[derive(De)]
pub(super) struct ItemWire {
    /// Item type
    #[serde(rename = "type")]
    item_type: String,
    /// Item ID
    id: Option<String>,
    /// Item status
    status: Option<String>,
    /// Role, including those `MessageRole` lacks
    role: Option<Value>,
    /// Content parts
    #[serde(default, deserialize_with = "null_as_default")]
    content: Vec<ContentPart>,
    /// Everything else
    #[serde(flatten)]
    extra: Unmodeled<HashMap<String, Value>>,
}

impl From<ItemWire> for ResponseItem {
    fn from(wire: ItemWire) -> Self {
        let mut extra = wire.extra;
        let role = wire.role.and_then(|role| {
            let known = MessageRole::deserialize(&role).ok();
            if known.is_none() {
                extra.insert("role".into(), role);
            }
            known
        });
        Self {
            item_type: wire.item_type,
            id: wire.id,
            status: wire.status,
            role,
            content: wire.content,
            extra,
        }
    }
}
