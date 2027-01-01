//! # Model Helpers
//!
//! Utility functions and helpers for working with models.

use crate::models::models::shutdowns::without_snapshot_date;
use crate::models::models::{Model, ModelCapabilities, ModelFamily};
use std::cmp::Ordering;

/// Utility functions for working with models
pub struct ModelUtils;

impl ModelUtils {
    /// Extract the base model name from a versioned model ID
    ///
    /// # Examples
    ///
    /// ```
    /// use openai_rust_sdk::api::models::helpers::ModelUtils;
    ///
    /// assert_eq!(
    ///     ModelUtils::extract_base_model_name("gpt-3.5-turbo-0613"),
    ///     "gpt-3.5-turbo"
    /// );
    /// assert_eq!(ModelUtils::extract_base_model_name("gpt-4-32k"), "gpt-4");
    /// assert_eq!(
    ///     ModelUtils::extract_base_model_name("gpt-5.4-mini-2026-03-17"),
    ///     "gpt-5.4-mini"
    /// );
    /// assert_eq!(
    ///     ModelUtils::extract_base_model_name("gpt-3.5-turbo-16k-0125"),
    ///     "gpt-3.5-turbo"
    /// );
    /// // Only the end is a version.
    /// let mine = "ft:gpt-4o-mini:acme:my-chatbot:9Z";
    /// assert_eq!(ModelUtils::extract_base_model_name(mine), mine);
    /// ```
    #[must_use]
    pub fn extract_base_model_name(model_id: &str) -> String {
        // Remove common version suffixes
        let suffixes = [
            "-0125",
            "-0301",
            "-0314",
            "-0613",
            "-1106",
            "-16k",
            "-32k",
            "-instruct",
            "-chat-latest",
            "-chat",
        ];

        let mut base_name = without_snapshot_date(model_id);
        while let Some(shorter) = suffixes
            .iter()
            .find_map(|suffix| base_name.strip_suffix(suffix))
        {
            base_name = shorter;
        }

        base_name.to_string()
    }

    /// Check if two models are from the same family
    ///
    /// # Examples
    ///
    /// ```
    /// use openai_rust_sdk::api::models::helpers::ModelUtils;
    ///
    /// assert!(ModelUtils::are_same_family(
    ///     "gpt-3.5-turbo",
    ///     "gpt-3.5-turbo-16k"
    /// ));
    /// assert!(!ModelUtils::are_same_family("gpt-4", "dall-e-3"));
    /// ```
    #[must_use]
    pub fn are_same_family(model_id_1: &str, model_id_2: &str) -> bool {
        let family = ModelCapabilities::classify_family(model_id_1);
        if family == ModelFamily::Unknown {
            // Two models that the crate doesn't know have nothing else in common.
            return without_snapshot_date(model_id_1) == without_snapshot_date(model_id_2);
        }
        family == ModelCapabilities::classify_family(model_id_2)
    }

    /// Get the newest model from a list by creation timestamp
    #[must_use]
    pub fn get_newest_model(models: &[Model]) -> Option<&Model> {
        models.iter().max_by_key(|model| model.created)
    }

    /// Get the oldest model from a list by creation timestamp
    #[must_use]
    pub fn get_oldest_model(models: &[Model]) -> Option<&Model> {
        models.iter().min_by_key(|model| model.created)
    }

    /// Sort models by preference (non-deprecated, premium tier, newest)
    ///
    /// This function sorts models in place, prioritizing:
    /// 1. Non-deprecated models first
    /// 2. Higher tier models. Experimental ones, such as previews, count as the highest tier.
    /// 3. Newer models by creation date
    /// 4. Models with a larger known context window
    pub fn sort_by_preference(models: &mut [Model]) {
        models.sort_by(Self::compare_by_preference);
    }

    /// Order two models, the preferred one first.
    ///
    /// The context window comes last, because it isn't known for every model:
    /// a rule that skips it for some pairs only would not give a total order.
    pub(super) fn compare_by_preference(a: &Model, b: &Model) -> Ordering {
        let (a_caps, b_caps) = (a.capabilities(), b.capabilities());
        a.is_deprecated()
            .cmp(&b.is_deprecated())
            .then_with(|| {
                b_caps
                    .tier
                    .partial_cmp(&a_caps.tier)
                    .unwrap_or(Ordering::Equal)
            })
            .then_with(|| b.created.cmp(&a.created))
            .then_with(|| b_caps.max_tokens.cmp(&a_caps.max_tokens))
    }

    /// Filter models by a minimum context window size
    ///
    /// Returns models that have at least the specified number of maximum tokens. Models without a
    /// known limit are left out.
    #[must_use]
    pub fn filter_by_min_context(models: &[Model], min_tokens: u32) -> Vec<&Model> {
        models
            .iter()
            .filter(|model| model.capabilities().has_max_tokens(min_tokens))
            .collect()
    }

    /// Get models that support function calling
    #[must_use]
    pub fn get_function_calling_models(models: &[Model]) -> Vec<&Model> {
        models
            .iter()
            .filter(|model| model.capabilities().supports_function_calling)
            .collect()
    }

    /// Get models that support vision/image analysis
    #[must_use]
    pub fn get_vision_models(models: &[Model]) -> Vec<&Model> {
        models
            .iter()
            .filter(|model| model.capabilities().supports_vision)
            .collect()
    }

    /// Calculate the average creation timestamp for a set of models
    #[must_use]
    pub fn average_creation_time(models: &[Model]) -> Option<i64> {
        if models.is_empty() {
            return None;
        }

        let sum: i64 = models.iter().map(|m| m.created as i64).sum();
        Some(sum / models.len() as i64)
    }
}
