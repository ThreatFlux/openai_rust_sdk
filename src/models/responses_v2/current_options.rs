//! Current Responses options added without changing the existing request layout.

use super::{CreateResponseRequest, MultiAgentConfig};
pub use crate::models::agents::{AccessPrograms, CyberAccessProgram};
use crate::models::shapes::{Unmodeled, setters, string_enum};
use crate::{De, Ser};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// Retention requested for a model's prompt-cache entries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Ser, De)]
pub enum PromptCacheRetention {
    /// Retain entries in memory.
    #[serde(rename = "in_memory")]
    InMemory,
    /// Request a 24-hour cache lifetime where the model supports it.
    #[serde(rename = "24h")]
    TwentyFourHours,
}

/// A supported model-managed context operation.
#[derive(Debug, Clone, PartialEq, Eq, Ser, De)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ContextManagement {
    /// Automatically compact context at the optional input-token threshold.
    Compaction {
        /// Threshold at which the server should compact context.
        #[serde(skip_serializing_if = "Option::is_none")]
        compact_threshold: Option<u64>,
    },
}

string_enum! {
    /// How soon a background response has to finish.
    pub enum CompletionWindow {
        /// As soon as possible, at the regular price
        Soonest = "soonest",
        /// Within two hours, at a discount
        TwoHours = "2h",
        /// Within eight hours, at a discount
        EightHours = "8h",
    }

    /// What happens to content that moderation flags.
    pub enum ModerationMode {
        /// Only report the scores
        Score = "score",
        /// Block flagged content
        Block = "block",
    }

    /// Whether image context is compressed.
    pub enum ImageContextCompression {
        /// Let the model, transport and input decide
        Auto = "auto",
        /// Compress. Models without support reject this.
        Enabled = "enabled",
        /// Don't compress
        Disabled = "disabled",
    }
}

/// Options of a background response.
///
/// The discounted windows need `background: true`, standard processing and no
/// streaming.
#[derive(Debug, Clone, Default, PartialEq, Eq, Ser, De)]
#[non_exhaustive]
pub struct BackgroundOptions {
    /// How soon the response has to finish. Defaults to `soonest`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub completion_window: Option<CompletionWindow>,
    /// Your own identifier that groups related background requests for
    /// scheduling. It adds no history to the input.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub continuation_id: Option<String>,
}

/// Moderation of one direction, input or output.
#[derive(Debug, Clone, PartialEq, Eq, Ser, De)]
#[non_exhaustive]
pub struct ModerationRule {
    /// What happens to flagged content
    pub mode: ModerationMode,
}

/// What moderation does with flagged input and output.
#[derive(Debug, Clone, Default, PartialEq, Eq, Ser, De)]
#[non_exhaustive]
pub struct ModerationPolicy {
    /// Rule for the input
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input: Option<ModerationRule>,
    /// Rule for the output
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output: Option<ModerationRule>,
}

/// Moderation that runs on the input and output of a response.
#[derive(Debug, Clone, PartialEq, Eq, Ser, De)]
#[non_exhaustive]
pub struct ModerationOptions {
    /// Moderation model, such as `omni-moderation-latest`
    pub model: String,
    /// What to do with flagged content
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub policy: Option<ModerationPolicy>,
}

impl ModerationOptions {
    /// Moderate with `model`
    #[must_use]
    pub fn new(model: impl Into<String>) -> Self {
        Self {
            model: model.into(),
            policy: None,
        }
    }

    /// Choose what happens to flagged input
    #[must_use]
    pub fn with_input_mode(mut self, mode: ModerationMode) -> Self {
        self.policy.get_or_insert_default().input = Some(ModerationRule { mode });
        self
    }

    /// Choose what happens to flagged output
    #[must_use]
    pub fn with_output_mode(mut self, mode: ModerationMode) -> Self {
        self.policy.get_or_insert_default().output = Some(ModerationRule { mode });
        self
    }
}

/// Image options of a whole request.
#[derive(Debug, Clone, Default, PartialEq, Eq, Ser, De)]
#[non_exhaustive]
pub struct ResponseImageOptions {
    /// Image context compression. When you replay history with the same model,
    /// repeat the value that the earlier response reported.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context_compression: Option<ImageContextCompression>,
}

/// Routing for storage that you host yourself.
#[derive(Debug, Clone, Default, PartialEq, Eq, Ser, De)]
#[non_exhaustive]
pub struct StorageRouting {
    /// Key that selects the storage
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub routing_key: Option<String>,
}

/// Defines `new` for option structs that start empty
macro_rules! empty_new {
    ($($name:ident),+) => { $(
        impl $name {
            /// Start empty; every field is optional
            #[must_use]
            pub fn new() -> Self {
                Self::default()
            }
        }
    )+ };
}

empty_new!(BackgroundOptions, ResponseImageOptions, StorageRouting);

setters! {
    BackgroundOptions {
        with_completion_window(completion_window: CompletionWindow);
        with_continuation_id(continuation_id: into String);
    }
}

setters! {
    ResponseImageOptions {
        with_context_compression(context_compression: ImageContextCompression);
    }
}

setters! {
    StorageRouting {
        with_routing_key(routing_key: into String);
    }
}

/// Current optional create fields supplied alongside an existing request.
#[derive(Debug, Clone, Default, Ser, De)]
pub struct ResponseCreateOptions {
    /// Automatic context-management operations supported by the model.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub context_management: Option<Vec<ContextManagement>>,
    /// Prompt-cache retention supported by the model.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prompt_cache_retention: Option<PromptCacheRetention>,
    /// Moderation of the input and output.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub moderation: Option<ModerationOptions>,
    /// Options for `background: true`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub background_options: Option<BackgroundOptions>,
    /// Domain-specific access programs, such as the Cyber program.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub access_programs: Option<AccessPrograms>,
    /// Image options of the whole request.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image: Option<ResponseImageOptions>,
    /// Routing for storage that you host yourself.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub storage_routing: Option<StorageRouting>,
    /// Server-hosted subagents. Only `BetaResponsesApi` accepts this.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub multi_agent: Option<MultiAgentConfig>,
    /// Request fields this crate doesn't model. They replace a modelled field
    /// of the same name.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

setters! {
    ResponseCreateOptions {
        with_context_management(context_management: Vec<ContextManagement>);
        with_prompt_cache_retention(prompt_cache_retention: PromptCacheRetention);
        with_moderation(moderation: ModerationOptions);
        with_background_options(background_options: BackgroundOptions);
        with_access_programs(access_programs: AccessPrograms);
        with_image(image: ResponseImageOptions);
        with_storage_routing(storage_routing: StorageRouting);
        with_multi_agent(multi_agent: MultiAgentConfig);
    }
}

impl ResponseCreateOptions {
    /// Start empty; every field is optional
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Send a request field this crate doesn't model
    #[must_use]
    pub fn with_extra(mut self, name: impl Into<String>, value: impl Into<Value>) -> Self {
        self.extra.insert(name.into(), value.into());
        self
    }

    /// Serialize the existing request and these documented optional fields.
    pub fn to_payload(&self, request: &CreateResponseRequest) -> serde_json::Result<Value> {
        let mut payload = request.to_payload()?;
        if let (Some(target), Value::Object(options)) =
            (payload.as_object_mut(), serde_json::to_value(self)?)
        {
            target.extend(options);
        }
        Ok(payload)
    }

    /// Serialize the request like [`to_payload`](Self::to_payload), with streaming on
    pub(crate) fn to_streaming_payload(
        &self,
        request: &CreateResponseRequest,
    ) -> serde_json::Result<Value> {
        let mut payload = self.to_payload(request)?;
        payload["stream"] = Value::Bool(true);
        Ok(payload)
    }
}
