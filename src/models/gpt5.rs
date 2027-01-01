//! Model constants and reasoning configuration for the GPT-5 and GPT-6 families

use crate::models::models::classification::base_model;
use crate::models::shapes::setters;
use crate::{De, Ser};
use serde::{self, Deserialize, Serialize};

/// Model constants for the GPT-5 and GPT-6 families.
///
/// Constants marked deprecated name a model that OpenAI has shut down or has
/// scheduled to shut down. Their notes give the date and the replacement that
/// OpenAI recommends.
pub mod models {
    /// GPT-6.3 Astra - most capable model, for the most demanding work.
    pub const GPT_6_3_ASTRA: &str = "gpt-6.3-astra";
    /// GPT-6.2 Astra - previous Astra model.
    pub const GPT_6_2_ASTRA: &str = "gpt-6.2-astra";
    /// GPT-6 Astra - first Astra model.
    pub const GPT_6_ASTRA: &str = "gpt-6-astra";
    /// GPT-6.2 Sol - current model for complex work at a lower cost than Astra.
    pub const GPT_6_2_SOL: &str = "gpt-6.2-sol";
    /// GPT-6.1 Sol - previous Sol model.
    pub const GPT_6_1_SOL: &str = "gpt-6.1-sol";
    /// GPT-6 Sol - first Sol model of the GPT-6 family.
    pub const GPT_6_SOL: &str = "gpt-6-sol";
    /// GPT-6.1 Terra - current balanced model.
    pub const GPT_6_1_TERRA: &str = "gpt-6.1-terra";
    /// GPT-6 Luna - current efficient model for focused, high-volume work.
    pub const GPT_6_LUNA: &str = "gpt-6-luna";

    /// GPT-5.6 Sol - high-end GPT-5 family reasoning model.
    pub const GPT_5_6_SOL: &str = "gpt-5.6-sol";
    /// GPT-5.6 Terra - balanced GPT-5 family reasoning model.
    pub const GPT_5_6_TERRA: &str = "gpt-5.6-terra";
    /// GPT-5.6 Luna - efficient GPT-5 family reasoning model.
    pub const GPT_5_6_LUNA: &str = "gpt-5.6-luna";
    /// GPT-5.5 - general-purpose reasoning model.
    pub const GPT_5_5: &str = "gpt-5.5";
    /// GPT-5.4 - general-purpose reasoning model.
    pub const GPT_5_4: &str = "gpt-5.4";
    /// GPT-5.4 Mini - compact reasoning model.
    pub const GPT_5_4_MINI: &str = "gpt-5.4-mini";
    /// GPT-5.4 Nano - high-throughput reasoning model.
    #[deprecated(since = "4.0.0", note = "shuts down on 2027-04-01; use GPT_6_LUNA")]
    pub const GPT_5_4_NANO: &str = "gpt-5.4-nano";
    /// GPT-5.3 Chat Latest - chat-optimized model.
    #[deprecated(since = "4.0.0", note = "shut down on 2026-08-10; use GPT_5_6_SOL")]
    pub const GPT_5_3_CHAT_LATEST: &str = "gpt-5.3-chat-latest";

    /// GPT-5.
    #[deprecated(since = "4.0.0", note = "shut down on 2026-12-11; use GPT_6_2_SOL")]
    pub const GPT_5: &str = "gpt-5";
    /// GPT-5 Mini.
    #[deprecated(since = "4.0.0", note = "shut down on 2026-12-11; use GPT_6_1_TERRA")]
    pub const GPT_5_MINI: &str = "gpt-5-mini";
    /// GPT-5 Nano.
    #[deprecated(since = "4.0.0", note = "shut down on 2026-12-11; use GPT_6_LUNA")]
    pub const GPT_5_NANO: &str = "gpt-5-nano";
    /// GPT-5 Chat Latest.
    #[deprecated(since = "4.0.0", note = "shut down on 2026-07-23; use GPT_5_6_SOL")]
    pub const GPT_5_CHAT_LATEST: &str = "gpt-5-chat-latest";
    /// GPT-5 snapshot from 2025-08-07.
    #[deprecated(since = "4.0.0", note = "shut down on 2026-12-11; use GPT_6_2_SOL")]
    pub const GPT_5_2025_08_07: &str = "gpt-5-2025-08-07";
    /// GPT-5 snapshot from 2025-01-01 (never released; retained for compatibility).
    #[deprecated(since = "1.6.0", note = "use GPT_6_2_SOL")]
    pub const GPT_5_2025_01_01: &str = "gpt-5-2025-01-01";
    /// GPT-5 Mini snapshot from 2025-08-07.
    #[deprecated(since = "4.0.0", note = "shut down on 2026-12-11; use GPT_6_1_TERRA")]
    pub const GPT_5_MINI_2025_08_07: &str = "gpt-5-mini-2025-08-07";
    /// GPT-5 Mini snapshot from 2025-01-01 (never released; retained for compatibility).
    #[deprecated(since = "1.6.0", note = "use GPT_6_1_TERRA")]
    pub const GPT_5_MINI_2025_01_01: &str = "gpt-5-mini-2025-01-01";
    /// GPT-5 Nano snapshot from 2025-08-07.
    #[deprecated(since = "4.0.0", note = "shut down on 2026-12-11; use GPT_6_LUNA")]
    pub const GPT_5_NANO_2025_08_07: &str = "gpt-5-nano-2025-08-07";
    /// GPT-5 Nano snapshot from 2025-01-01 (never released; retained for compatibility).
    #[deprecated(since = "1.6.0", note = "use GPT_6_LUNA")]
    pub const GPT_5_NANO_2025_01_01: &str = "gpt-5-nano-2025-01-01";

    /// GPT-4.1.
    #[deprecated(since = "4.0.0", note = "shuts down on 2027-01-14; use GPT_6_LUNA")]
    pub const GPT_4_1: &str = "gpt-4.1";
    /// GPT-4.1 Mini.
    #[deprecated(since = "4.0.0", note = "shuts down on 2027-01-14; use GPT_6_LUNA")]
    pub const GPT_4_1_MINI: &str = "gpt-4.1-mini";
    /// GPT-4.1 Nano.
    #[deprecated(since = "4.0.0", note = "shut down on 2026-10-23; use GPT_5_6_LUNA")]
    pub const GPT_4_1_NANO: &str = "gpt-4.1-nano";
    /// GPT-4.
    #[deprecated(since = "4.0.0", note = "shut down on 2026-10-23; use GPT_5_6_SOL")]
    pub const GPT_4: &str = "gpt-4";
    /// GPT-4 Turbo.
    #[deprecated(since = "4.0.0", note = "shut down on 2026-10-23; use GPT_5_6_SOL")]
    pub const GPT_4_TURBO: &str = "gpt-4-turbo";
    /// GPT-3.5 Turbo.
    #[deprecated(since = "4.0.0", note = "shut down on 2026-10-23; use GPT_5_6_TERRA")]
    pub const GPT_3_5_TURBO: &str = "gpt-3.5-turbo";
    /// o3 reasoning model.
    #[deprecated(since = "4.0.0", note = "shut down on 2026-12-11; use GPT_6_2_SOL")]
    pub const O3: &str = "o3";
    /// o4-mini reasoning model.
    #[deprecated(since = "4.0.0", note = "shut down on 2026-10-23; use GPT_5_6_TERRA")]
    pub const O4_MINI: &str = "o4-mini";
}

/// Reasoning effort levels for GPT-5 models
#[derive(Debug, Clone, Copy, Ser, De, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum ReasoningEffort {
    /// Disable reasoning where supported.
    None,
    /// Very few reasoning tokens for fastest time-to-first-token
    Minimal,
    /// Favors speed and fewer tokens (default for o3-like behavior)
    Low,
    /// Balanced reasoning. This is the default of the type. A request without an effort gets the
    /// default of the model, which can be another one.
    #[default]
    Medium,
    /// More thorough reasoning for complex tasks
    High,
    /// Extra-high reasoning effort.
    XHigh,
    /// Maximum reasoning effort for models that support it.
    Max,
}

/// Reasoning execution mode.
#[derive(Debug, Clone, Copy, Ser, De, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ReasoningMode {
    /// Standard reasoning execution.
    Standard,
    /// Pro reasoning execution.
    Pro,
}

/// Reasoning summary detail requested from the model.
#[derive(Debug, Clone, Copy, Ser, De, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ReasoningSummary {
    /// Let the model choose the summary detail.
    Auto,
    /// Return a concise summary.
    Concise,
    /// Return a detailed summary.
    Detailed,
}

/// Which reasoning items should be carried into later turns.
#[derive(Debug, Clone, Copy, Ser, De, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ReasoningContext {
    /// Let the model choose the context mode.
    Auto,
    /// Keep only the current turn's reasoning.
    CurrentTurn,
    /// Keep reasoning from all turns.
    AllTurns,
}

/// Prompt-cache retention mode for GPT-5.6 and later.
#[derive(Debug, Clone, Copy, Ser, De, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum PromptCacheMode {
    /// Allow the service to create an implicit breakpoint.
    Implicit,
    /// Use only explicit breakpoints.
    Explicit,
}

/// Prompt-cache time-to-live.
#[derive(Debug, Clone, Copy, Ser, De, PartialEq, Eq)]
#[non_exhaustive]
pub enum PromptCacheTtl {
    /// Retain cache entries for at least thirty minutes.
    #[serde(rename = "30m")]
    ThirtyMinutes,
    /// Retain cache entries for at least twelve hours. Compaction doesn't accept this.
    #[serde(rename = "12h")]
    TwelveHours,
}

/// Prompt-cache controls for GPT-5.6 and later.
#[derive(Debug, Clone, Ser, De, Default)]
pub struct PromptCacheOptions {
    /// Minimum cache retention period.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ttl: Option<PromptCacheTtl>,
    /// Implicit or explicit breakpoint behavior.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mode: Option<PromptCacheMode>,
    /// Fill the cache without generating output. For response creation only.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prewarm: Option<bool>,
    /// Earlier response to compare with. The reply then explains a cache miss in
    /// `prompt_cache_diagnostics`. For response creation only.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub comparison_response_id: Option<String>,
}

setters! {
    PromptCacheOptions {
        with_ttl(ttl: PromptCacheTtl);
        with_mode(mode: PromptCacheMode);
        with_prewarm(prewarm: bool);
        with_comparison_response_id(comparison_response_id: into String);
    }
}

/// Verbosity levels for GPT-5 output
#[derive(Debug, Clone, Copy, Ser, De, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum Verbosity {
    /// Concise answers with minimal commentary
    Low,
    /// Balanced output (default)
    #[default]
    Medium,
    /// Thorough explanations and detailed responses
    High,
}

/// How long a model may keep reasoning across tool calls.
#[derive(Debug, Clone, Copy, Ser, De, PartialEq, Eq)]
#[non_exhaustive]
pub enum ReasoningDeadline {
    /// Up to 24 hours, including the time spent waiting for tools.
    #[serde(rename = "24h")]
    TwentyFourHours,
}

/// Reasoning that persists until a deadline.
#[derive(Debug, Clone, Copy, Ser, De, PartialEq, Eq)]
#[non_exhaustive]
pub struct PersistentReasoning {
    /// Time allowed for the turn.
    pub deadline: ReasoningDeadline,
}

/// Experimental reasoning capabilities.
#[derive(Debug, Clone, Default, Ser, De, PartialEq, Eq)]
#[non_exhaustive]
pub struct ExperimentalReasoning {
    /// Persistent reasoning. It needs the `clock` tool and no `effort`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub persistent: Option<PersistentReasoning>,
}

/// Reasoning configuration for GPT-5 models
#[derive(Debug, Clone, Ser, De, Default)]
pub struct ReasoningConfig {
    /// Standard or pro reasoning execution.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mode: Option<ReasoningMode>,
    /// The effort level for reasoning
    #[serde(skip_serializing_if = "Option::is_none")]
    pub effort: Option<ReasoningEffort>,
    /// Summary detail to return.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub summary: Option<ReasoningSummary>,
    /// Reasoning context retained across turns.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub context: Option<ReasoningContext>,
    /// Experimental capabilities.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub experimental: Option<ExperimentalReasoning>,
}

impl ReasoningConfig {
    /// Create a new reasoning config with specified effort
    #[must_use]
    pub fn new(effort: ReasoningEffort) -> Self {
        Self {
            effort: Some(effort),
            ..Self::default()
        }
    }

    /// Let the turn go on for up to 24 hours, including waits for tools.
    ///
    /// The request also needs the `clock` tool. The API accepts no `effort` with it.
    #[must_use]
    pub fn persistent_24h() -> Self {
        Self {
            experimental: Some(ExperimentalReasoning {
                persistent: Some(PersistentReasoning {
                    deadline: ReasoningDeadline::TwentyFourHours,
                }),
            }),
            ..Self::default()
        }
    }

    /// Create minimal reasoning config for fastest responses
    #[must_use]
    pub fn minimal() -> Self {
        Self::new(ReasoningEffort::Minimal)
    }

    /// Create low reasoning config for speed
    #[must_use]
    pub fn low() -> Self {
        Self::new(ReasoningEffort::Low)
    }

    /// Create medium reasoning config
    #[must_use]
    pub fn medium() -> Self {
        Self::new(ReasoningEffort::Medium)
    }

    /// Create high reasoning config for complex tasks
    #[must_use]
    pub fn high() -> Self {
        Self::new(ReasoningEffort::High)
    }

    /// Create a maximum-effort reasoning config.
    #[must_use]
    pub fn max() -> Self {
        Self::new(ReasoningEffort::Max)
    }

    /// Set the reasoning execution mode.
    #[must_use]
    pub fn with_mode(mut self, mode: ReasoningMode) -> Self {
        self.mode = Some(mode);
        self
    }

    /// Set the reasoning summary detail.
    #[must_use]
    pub fn with_summary(mut self, summary: ReasoningSummary) -> Self {
        self.summary = Some(summary);
        self
    }

    /// Set the cross-turn reasoning context.
    #[must_use]
    pub fn with_context(mut self, context: ReasoningContext) -> Self {
        self.context = Some(context);
        self
    }
}

/// Text output configuration for GPT-5 models
#[derive(Debug, Clone, Ser, De, Default)]
pub struct TextConfig {
    /// The verbosity level for output
    #[serde(skip_serializing_if = "Option::is_none")]
    pub verbosity: Option<Verbosity>,

    /// Format for the text output (for structured outputs)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub format: Option<serde_json::Value>,
}

impl TextConfig {
    /// Create a new text config with specified verbosity
    #[must_use]
    pub fn new(verbosity: Verbosity) -> Self {
        Self {
            verbosity: Some(verbosity),
            format: None,
        }
    }

    /// Create low verbosity config for concise responses
    #[must_use]
    pub fn low() -> Self {
        Self::new(Verbosity::Low)
    }

    /// Create medium verbosity config (default)
    #[must_use]
    pub fn medium() -> Self {
        Self::new(Verbosity::Medium)
    }

    /// Create high verbosity config for detailed responses
    #[must_use]
    pub fn high() -> Self {
        Self::new(Verbosity::High)
    }

    /// Set the format for structured outputs
    #[must_use]
    pub fn with_format(mut self, format: serde_json::Value) -> Self {
        self.format = Some(format);
        self
    }
}

/// GPT-5 model selection helper
pub struct GPT5ModelSelector;

impl GPT5ModelSelector {
    /// Select the best model for complex reasoning tasks
    #[must_use]
    pub const fn for_complex_reasoning() -> &'static str {
        models::GPT_6_2_SOL
    }

    /// Select the best model for cost-optimized reasoning
    #[must_use]
    pub const fn for_cost_optimized() -> &'static str {
        models::GPT_6_1_TERRA
    }

    /// Select the best model for high-throughput tasks
    #[must_use]
    pub const fn for_high_throughput() -> &'static str {
        models::GPT_6_LUNA
    }

    /// Select the best model for coding tasks
    #[must_use]
    pub const fn for_coding() -> &'static str {
        models::GPT_6_2_SOL
    }

    /// Select the best model for chat applications
    #[must_use]
    pub const fn for_chat() -> &'static str {
        models::GPT_5_6_SOL
    }

    /// Get the replacement that OpenAI recommends for an older model.
    ///
    /// Dated snapshots such as `gpt-4.1-2025-04-14` map like their base model.
    /// A fine-tuned model maps like the model it is based on, and one that is not on OpenAI's
    /// deprecation list to GPT-6.2 Sol. This is for text models. For audio and image models, the
    /// notes of their deprecated constants name the replacement.
    #[must_use]
    pub fn migration_from(old_model: &str) -> &'static str {
        // Longer prefixes come first, so `gpt-4.1-nano` never matches `gpt-4.1`.
        const REPLACEMENTS: &[(&str, &str)] = &[
            ("gpt-5.4-nano", models::GPT_6_LUNA),
            ("gpt-5.3-chat", models::GPT_5_6_SOL),
            ("gpt-5.2-chat", models::GPT_5_6_SOL),
            ("gpt-5.1-codex-mini", models::GPT_5_6_TERRA),
            ("gpt-5-chat", models::GPT_5_6_SOL),
            ("gpt-5-codex", models::GPT_5_6_SOL),
            ("gpt-5-mini", models::GPT_6_1_TERRA),
            ("gpt-5-nano", models::GPT_6_LUNA),
            ("gpt-4.1-nano", models::GPT_5_6_LUNA),
            ("gpt-4.1", models::GPT_6_LUNA),
            ("gpt-4o-2024-05-13", models::GPT_5_6_SOL),
            ("gpt-4o", models::GPT_6_LUNA),
            ("gpt-4", models::GPT_5_6_SOL),
            ("gpt-3.5", models::GPT_5_6_TERRA),
            ("o4-mini", models::GPT_5_6_TERRA),
            ("o3-mini", models::GPT_5_6_SOL),
            ("o1", models::GPT_5_6_SOL),
        ];
        let old_model = base_model(old_model);
        REPLACEMENTS
            .iter()
            .find(|(prefix, _)| old_model.starts_with(prefix))
            .map_or(models::GPT_6_2_SOL, |(_, replacement)| replacement)
    }
}

/// Whether a model name belongs to the GPT-6 family.
pub(crate) fn is_gpt6_model(model: &str) -> bool {
    base_model(model.trim_start()).starts_with("gpt-6")
}

/// The minor version of a GPT-5 model such as `gpt-5.4-nano`, or `None` for `gpt-5` itself.
pub(crate) fn gpt5_minor_version(model: &str) -> Option<u32> {
    let version = base_model(model.trim_start()).strip_prefix("gpt-5.")?;
    version.split('-').next()?.parse().ok()
}

/// Whether a model reasons before it answers, so that Chat Completions rejects
/// `max_tokens` and sampling controls for it.
pub(crate) fn is_reasoning_model(model: &str) -> bool {
    let model = base_model(model.trim_start());
    is_gpt6_model(model)
        || model.starts_with("gpt-5")
        || ["o1", "o3", "o4"]
            .iter()
            .any(|prefix| model.starts_with(prefix))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn current_reasoning_configuration_serializes() {
        let config = ReasoningConfig::max()
            .with_mode(ReasoningMode::Pro)
            .with_summary(ReasoningSummary::Detailed)
            .with_context(ReasoningContext::AllTurns);
        let value = serde_json::to_value(config).expect("reasoning JSON");

        assert_eq!(value["effort"], "max");
        assert_eq!(value["mode"], "pro");
        assert_eq!(value["summary"], "detailed");
        assert_eq!(value["context"], "all_turns");
    }

    #[test]
    fn current_prompt_cache_configuration_serializes() {
        let options = PromptCacheOptions {
            ttl: Some(PromptCacheTtl::ThirtyMinutes),
            mode: Some(PromptCacheMode::Explicit),
            ..PromptCacheOptions::default()
        };
        let value = serde_json::to_value(options).expect("prompt cache JSON");
        assert_eq!(value, json!({"ttl": "30m", "mode": "explicit"}));

        let options = PromptCacheOptions::default()
            .with_ttl(PromptCacheTtl::TwelveHours)
            .with_prewarm(true)
            .with_comparison_response_id("resp_1");
        let value = serde_json::to_value(options).expect("prompt cache JSON");
        assert_eq!(
            value,
            json!({"ttl": "12h", "prewarm": true, "comparison_response_id": "resp_1"})
        );
    }

    #[test]
    fn persistent_reasoning_serializes_without_effort() {
        assert_eq!(
            serde_json::to_value(ReasoningConfig::persistent_24h()).expect("reasoning JSON"),
            json!({"experimental": {"persistent": {"deadline": "24h"}}})
        );
    }

    #[test]
    fn model_selector_returns_available_models() {
        assert_eq!(GPT5ModelSelector::for_complex_reasoning(), "gpt-6.2-sol");
        assert_eq!(GPT5ModelSelector::for_cost_optimized(), "gpt-6.1-terra");
        assert_eq!(GPT5ModelSelector::for_high_throughput(), "gpt-6-luna");
        assert_eq!(GPT5ModelSelector::for_coding(), "gpt-6.2-sol");
        assert_eq!(GPT5ModelSelector::for_chat(), "gpt-5.6-sol");
    }

    #[test]
    fn migration_follows_the_published_replacements() {
        for (old, new) in [
            ("gpt-5", "gpt-6.2-sol"),
            ("gpt-5-2025-08-07", "gpt-6.2-sol"),
            ("gpt-5-mini", "gpt-6.1-terra"),
            ("gpt-5-nano-2025-08-07", "gpt-6-luna"),
            ("gpt-5.3-chat-latest", "gpt-5.6-sol"),
            ("gpt-5.4-nano", "gpt-6-luna"),
            ("gpt-4.1", "gpt-6-luna"),
            ("gpt-4.1-mini-2025-04-14", "gpt-6-luna"),
            ("gpt-4.1-nano", "gpt-5.6-luna"),
            ("gpt-4o-mini", "gpt-6-luna"),
            ("gpt-4-turbo", "gpt-5.6-sol"),
            ("gpt-3.5-turbo", "gpt-5.6-terra"),
            ("o3", "gpt-6.2-sol"),
            ("o3-mini", "gpt-5.6-sol"),
            ("o4-mini", "gpt-5.6-terra"),
            ("something-else", "gpt-6.2-sol"),
            ("ft:gpt-4.1-nano:org::id", "gpt-5.6-luna"),
        ] {
            assert_eq!(GPT5ModelSelector::migration_from(old), new, "{old}");
        }
    }

    #[test]
    fn reasoning_models_are_recognized() {
        for model in [
            "gpt-6-luna",
            "ft:o4-mini-2025-04-16:org::id",
            "gpt-6.3-astra",
            "gpt-5.6-sol",
            "o3",
            "o4-mini",
        ] {
            assert!(is_reasoning_model(model), "{model}");
        }
        for model in [
            "gpt-4o-mini",
            "gpt-4.1",
            "gpt-3.5-turbo",
            "omni-moderation-latest",
        ] {
            assert!(!is_reasoning_model(model), "{model}");
        }
    }
}
