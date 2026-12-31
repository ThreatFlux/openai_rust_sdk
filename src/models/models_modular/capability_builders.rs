//! # Model Capability Builders
//!
//! Functions to build capabilities for different model types.
//!
//! Prices and limits are stated only where OpenAI's current figure is known to
//! this crate. Everything else is `None`: look it up on OpenAI's pricing and
//! model pages instead of relying on a figure that may be out of date.

use super::enums::{CompletionType, ModelFamily, ModelTier};
use super::types::ModelCapabilities;

/// Published figures of one model
struct Facts {
    /// Model ID
    id: &'static str,
    /// Context window in tokens
    context: u32,
    /// Most output tokens of one response
    output: u32,
    /// Dollars for a million input, cached input and output tokens
    prices: [f64; 3],
}

/// Models with published figures known to this crate
const FACTS: &[Facts] = &[Facts {
    id: "gpt-6.2-sol",
    context: 1_050_000,
    output: 128_000,
    prices: [2.0, 0.1, 10.0],
}];

impl ModelCapabilities {
    /// Whether the known token limit is at least this high. An unknown limit isn't.
    pub(crate) fn has_max_tokens(&self, minimum: u32) -> bool {
        self.max_tokens.is_some_and(|tokens| tokens >= minimum)
    }

    /// Capabilities with nothing known but how the model is classified
    const fn bare(
        family: ModelFamily,
        tier: ModelTier,
        completion_types: Vec<CompletionType>,
    ) -> Self {
        Self {
            max_tokens: None,
            max_output_tokens: None,
            training_cutoff: None,
            completion_types,
            supports_function_calling: false,
            supports_vision: false,
            supports_code_interpreter: false,
            family,
            tier,
            input_cost_per_1m_tokens: None,
            cached_input_cost_per_1m_tokens: None,
            output_cost_per_1m_tokens: None,
        }
    }

    /// Create capabilities for GPT-4.1, GPT-5, GPT-6 and o-series models
    pub(crate) fn current_capabilities(
        model_id: &str,
        family: ModelFamily,
        tier: ModelTier,
    ) -> Self {
        let mut capabilities = Self {
            supports_function_calling: true,
            supports_vision: true,
            supports_code_interpreter: true,
            ..Self::bare(
                family,
                tier,
                vec![CompletionType::Chat, CompletionType::Code],
            )
        };
        if let Some(facts) = FACTS.iter().find(|facts| facts.id == model_id) {
            let [input, cached, output] = facts.prices;
            capabilities.max_tokens = Some(facts.context);
            capabilities.max_output_tokens = Some(facts.output);
            capabilities.input_cost_per_1m_tokens = Some(input);
            capabilities.cached_input_cost_per_1m_tokens = Some(cached);
            capabilities.output_cost_per_1m_tokens = Some(output);
        }
        capabilities
    }

    /// Create capabilities for GPT-4o models
    pub(crate) fn gpt4o_capabilities(family: ModelFamily, tier: ModelTier) -> Self {
        Self {
            max_tokens: Some(128_000),
            training_cutoff: Some("2023-10".to_string()),
            ..Self::current_capabilities("", family, tier)
        }
    }

    /// Create capabilities for GPT-4 Turbo models
    pub(crate) fn gpt4_turbo_capabilities(
        model_id: &str,
        family: ModelFamily,
        tier: ModelTier,
    ) -> Self {
        Self {
            max_tokens: Some(128_000),
            training_cutoff: Some("2023-04".to_string()),
            // The previews before April 2024 took text only, except for the vision one.
            supports_vision: model_id.contains("vision")
                || model_id == "gpt-4-turbo"
                || model_id.contains("gpt-4-turbo-2024"),
            ..Self::current_capabilities("", family, tier)
        }
    }

    /// Create capabilities for GPT-4 models
    pub(crate) fn gpt4_capabilities(model_id: &str, family: ModelFamily, tier: ModelTier) -> Self {
        Self {
            max_tokens: Some(if model_id.contains("32k") {
                32_768
            } else {
                8_192
            }),
            training_cutoff: Some("2021-09".to_string()),
            supports_vision: false,
            supports_code_interpreter: false,
            ..Self::current_capabilities("", family, tier)
        }
    }

    /// Create capabilities for GPT-3.5 models
    pub(crate) fn gpt35_capabilities(model_id: &str, family: ModelFamily, tier: ModelTier) -> Self {
        Self {
            max_tokens: Some(if model_id.contains("16k") {
                16_385
            } else {
                4_097
            }),
            training_cutoff: Some("2021-09".to_string()),
            supports_function_calling: !model_id.contains("0301"),
            supports_vision: false,
            supports_code_interpreter: false,
            ..Self::current_capabilities("", family, tier)
        }
    }

    /// Create capabilities for models that hold spoken conversations and call tools
    pub(crate) fn voice_capabilities(family: ModelFamily, tier: ModelTier) -> Self {
        Self {
            supports_function_calling: true,
            ..Self::bare(family, tier, vec![CompletionType::Audio])
        }
    }

    /// Create capabilities for models that serve one kind of completion
    pub(crate) fn single_purpose_capabilities(
        family: ModelFamily,
        tier: ModelTier,
        completion_type: CompletionType,
    ) -> Self {
        Self::bare(family, tier, vec![completion_type])
    }

    /// Create capabilities for embedding models
    pub(crate) fn embedding_capabilities(family: ModelFamily, tier: ModelTier) -> Self {
        Self {
            max_tokens: Some(8_192),
            ..Self::bare(family, tier, vec![CompletionType::Embeddings])
        }
    }

    /// Create capabilities for legacy models
    pub(crate) fn legacy_capabilities(family: ModelFamily, tier: ModelTier) -> Self {
        Self {
            max_tokens: Some(4_097),
            training_cutoff: Some("2021-09".to_string()),
            ..Self::bare(family, tier, vec![CompletionType::Text])
        }
    }

    /// Create capabilities for models this crate can't classify
    pub(crate) const fn unknown_capabilities(tier: ModelTier) -> Self {
        Self::bare(ModelFamily::Unknown, tier, Vec::new())
    }
}
