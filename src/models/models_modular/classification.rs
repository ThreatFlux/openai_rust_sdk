//! # Model Classification Helpers
//!
//! Utility functions for classifying and categorizing models.

use super::enums::{CompletionType, ModelFamily, ModelTier};
use super::shutdowns::is_long_gone;
use super::types::ModelCapabilities;

/// How a pattern of [`FAMILIES`] matches a model ID
enum Match {
    /// At the start
    Prefix,
    /// Anywhere
    Anywhere,
}

/// Families by model ID. The first match wins, so specific patterns come first.
const FAMILIES: &[(&str, Match, ModelFamily)] = &[
    ("moderation", Match::Anywhere, ModelFamily::Moderation),
    ("embedding", Match::Anywhere, ModelFamily::Embeddings),
    ("transcribe", Match::Anywhere, ModelFamily::Transcribe),
    ("realtime-whisper", Match::Anywhere, ModelFamily::Transcribe),
    ("realtime", Match::Anywhere, ModelFamily::Realtime),
    ("-tts", Match::Anywhere, ModelFamily::TTS),
    ("tts", Match::Prefix, ModelFamily::TTS),
    ("whisper", Match::Prefix, ModelFamily::Whisper),
    ("gpt-live", Match::Prefix, ModelFamily::Live),
    ("gpt-audio", Match::Prefix, ModelFamily::Audio),
    ("audio-preview", Match::Anywhere, ModelFamily::Audio),
    ("gpt-image", Match::Prefix, ModelFamily::GPTImage),
    ("chatgpt-image", Match::Prefix, ModelFamily::GPTImage),
    ("dall-e", Match::Prefix, ModelFamily::DALLE),
    ("sora", Match::Prefix, ModelFamily::Sora),
    ("gpt-6", Match::Prefix, ModelFamily::GPT6),
    ("gpt-5", Match::Prefix, ModelFamily::GPT5),
    ("gpt-4o", Match::Prefix, ModelFamily::GPT4o),
    ("chatgpt-4o", Match::Prefix, ModelFamily::GPT4o),
    ("gpt-4-turbo", Match::Prefix, ModelFamily::GPT4Turbo),
    ("gpt-4-1106", Match::Anywhere, ModelFamily::GPT4Turbo),
    ("gpt-4-0125", Match::Anywhere, ModelFamily::GPT4Turbo),
    ("gpt-4", Match::Prefix, ModelFamily::GPT4),
    ("gpt-3.5", Match::Prefix, ModelFamily::GPT35),
    ("o1", Match::Prefix, ModelFamily::OSeries),
    ("o3", Match::Prefix, ModelFamily::OSeries),
    ("o4", Match::Prefix, ModelFamily::OSeries),
];

/// The base model of a fine-tuned model ID such as `ft:gpt-4.1:org::id`
pub(super) fn base_model(model_id: &str) -> &str {
    model_id
        .strip_prefix("ft:")
        .map_or(model_id, |rest| rest.split(':').next().unwrap_or(rest))
}

impl ModelCapabilities {
    /// Create model capabilities from a model ID
    ///
    /// These come from the name alone. Prices and limits this crate doesn't know
    /// are `None`.
    #[must_use]
    pub fn from_model_id(model_id: &str) -> Self {
        let family = Self::classify_family(model_id);
        let tier = Self::classify_tier(model_id);
        let model_id = base_model(model_id);

        let single = |completion_type| {
            Self::single_purpose_capabilities(family, tier.clone(), completion_type)
        };
        match family {
            ModelFamily::GPT6 | ModelFamily::GPT5 | ModelFamily::OSeries => {
                Self::current_capabilities(model_id, family, tier)
            }
            ModelFamily::GPT4o => Self::gpt4o_capabilities(family, tier),
            ModelFamily::GPT4Turbo => Self::gpt4_turbo_capabilities(model_id, family, tier),
            // GPT-4.1 and GPT-4.5 share the family but not the limits of GPT-4
            ModelFamily::GPT4 if model_id.starts_with("gpt-4.") => {
                Self::current_capabilities(model_id, family, tier)
            }
            ModelFamily::GPT4 => Self::gpt4_capabilities(model_id, family, tier),
            ModelFamily::GPT35 => Self::gpt35_capabilities(model_id, family, tier),
            ModelFamily::DALLE | ModelFamily::GPTImage => single(CompletionType::Image),
            ModelFamily::Sora => single(CompletionType::Video),
            ModelFamily::Whisper
            | ModelFamily::TTS
            | ModelFamily::Transcribe
            | ModelFamily::Live => single(CompletionType::Audio),
            ModelFamily::Realtime => Self::voice_capabilities(family, tier),
            ModelFamily::Audio => Self {
                completion_types: vec![CompletionType::Chat, CompletionType::Audio],
                ..Self::voice_capabilities(family, tier)
            },
            ModelFamily::Embeddings => Self::embedding_capabilities(family, tier),
            ModelFamily::Moderation => single(CompletionType::Moderation),
            ModelFamily::Unknown if tier == ModelTier::Legacy => {
                Self::legacy_capabilities(family, tier)
            }
            ModelFamily::Unknown => Self::unknown_capabilities(tier),
        }
    }

    /// Classify the model family based on the model ID
    #[must_use]
    pub fn classify_family(model_id: &str) -> ModelFamily {
        let model_id = base_model(model_id);
        FAMILIES
            .iter()
            .find(|(pattern, position, _)| match position {
                Match::Prefix => model_id.starts_with(pattern),
                Match::Anywhere => model_id.contains(pattern),
            })
            .map_or(ModelFamily::Unknown, |(_, _, family)| *family)
    }

    /// Classify the model tier based on the model ID
    #[must_use]
    pub fn classify_tier(model_id: &str) -> ModelTier {
        let model_id = base_model(model_id);
        let has = |marker: &str| model_id.contains(marker);
        let is_reasoning = matches!(
            Self::classify_family(model_id),
            ModelFamily::GPT6 | ModelFamily::GPT5 | ModelFamily::OSeries
        );

        if is_long_gone(model_id) {
            ModelTier::Legacy
        } else if has("preview") || has("alpha") || has("beta") {
            ModelTier::Experimental
        } else if model_id.starts_with("gpt-4")
            || (is_reasoning && !["-terra", "-luna", "-mini", "-nano"].iter().any(|m| has(m)))
        {
            ModelTier::Premium
        } else {
            ModelTier::Standard
        }
    }

    /// Get estimated monthly cost for processing tokens, without cached input or
    /// discounts. `None` if this crate doesn't know the model's prices.
    #[must_use]
    pub fn estimate_monthly_cost(
        &self,
        input_tokens_per_month: u64,
        output_tokens_per_month: u64,
    ) -> Option<f64> {
        match (
            self.input_cost_per_1m_tokens,
            self.output_cost_per_1m_tokens,
        ) {
            (Some(input_cost), Some(output_cost)) => {
                let input_cost_total = (input_tokens_per_month as f64 / 1_000_000.0) * input_cost;
                let output_cost_total =
                    (output_tokens_per_month as f64 / 1_000_000.0) * output_cost;
                Some(input_cost_total + output_cost_total)
            }
            (Some(input_cost), None) => {
                Some((input_tokens_per_month as f64 / 1_000_000.0) * input_cost)
            }
            _ => None,
        }
    }
}
