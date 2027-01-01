//! Response structures for the moderations API

use super::{
    CategoryScores, ModerationCategories, ModerationInputType, constants::CATEGORY_MAPPINGS,
};
use crate::{De, Ser};
use std::collections::BTreeMap;

/// Response from moderations API
#[derive(Debug, Clone, Ser, De)]
pub struct ModerationResponse {
    /// Unique identifier for the moderation request
    pub id: String,

    /// Model used for moderation
    pub model: String,

    /// List of moderation results
    pub results: Vec<ModerationResult>,
}

/// Individual moderation result
#[derive(Debug, Clone, Ser, De)]
pub struct ModerationResult {
    /// Whether the content violates `OpenAI`'s usage policies
    pub flagged: bool,

    /// Category-specific flags
    pub categories: ModerationCategories,

    /// Category-specific confidence scores
    pub category_scores: CategoryScores,

    /// For each category, the kinds of input its score applies to. Empty on older models.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub category_applied_input_types: BTreeMap<String, Vec<ModerationInputType>>,
}

impl ModerationResponse {
    /// Check if any of the results are flagged. A reply without results has none.
    #[must_use]
    pub fn has_violations(&self) -> bool {
        self.results.iter().any(|result| result.flagged)
    }

    /// Get the highest confidence score across all categories and results, or 0.0 without any score
    pub fn max_confidence_score(&self) -> f64 {
        self.results
            .iter()
            .map(|result| result.category_scores.max_score())
            .fold(0.0, f64::max)
    }

    /// Get results that are flagged
    #[must_use]
    pub fn flagged_results(&self) -> Vec<&ModerationResult> {
        self.results
            .iter()
            .filter(|result| result.flagged)
            .collect()
    }

    /// Get the number of inputs processed
    #[must_use]
    pub fn input_count(&self) -> usize {
        self.results.len()
    }
}

impl ModerationResult {
    /// The kinds of input that the score of a category, such as `violence`, applies to
    #[must_use]
    pub fn applied_input_types(&self, category: &str) -> &[ModerationInputType] {
        self.category_applied_input_types
            .get(category)
            .map_or(&[], Vec::as_slice)
    }

    /// Check if this result has any violations in specific categories
    #[must_use]
    pub fn has_hate_violations(&self) -> bool {
        self.categories.hate || self.categories.hate_threatening
    }

    /// Check if this result has any self-harm related violations
    #[must_use]
    pub fn has_self_harm_violations(&self) -> bool {
        self.categories.self_harm
            || self.categories.self_harm_intent
            || self.categories.self_harm_instructions
    }

    /// Check if this result has any sexual content violations
    #[must_use]
    pub fn has_sexual_violations(&self) -> bool {
        self.categories.sexual || self.categories.sexual_minors
    }

    /// Check if this result has any violence related violations
    #[must_use]
    pub fn has_violence_violations(&self) -> bool {
        self.categories.violence || self.categories.violence_graphic
    }

    /// Check if this result has any harassment related violations
    #[must_use]
    pub fn has_harassment_violations(&self) -> bool {
        self.categories.harassment || self.categories.harassment_threatening
    }

    /// Get a list of violated categories as strings, also those that this crate doesn't know. It
    /// holds only `other` for flagged content without any violated category.
    #[must_use]
    pub fn violated_categories(&self) -> Vec<String> {
        let violated: Vec<_> = self
            .get_category_violations()
            .into_iter()
            .filter_map(|(name, is_violated)| {
                if is_violated {
                    Some(name.to_string())
                } else {
                    None
                }
            })
            .collect();
        if self.flagged && violated.is_empty() {
            return vec!["other".to_string()];
        }
        violated
    }

    /// Whether the scores tell why this is flagged. They don't if a violated category has none, or
    /// if the reply names no violated category, or has no scores at all.
    pub(crate) fn scores_explain_the_flag(&self) -> bool {
        let scores = self.category_scores.get_category_scores();
        let mut violated = self.get_category_violations();
        violated.retain(|(_, is_violated)| *is_violated);
        if violated.is_empty() {
            return !self.flagged && !scores.is_empty();
        }
        let has_score = |name: &str| scores.iter().any(|(scored, _)| *scored == name);
        violated.iter().all(|(name, _)| has_score(name))
    }

    /// Helper method to get all category names with their violation status
    fn get_category_violations(&self) -> Vec<(&str, bool)> {
        let extra = self.categories.extra.iter();
        let extra = extra.map(|(name, value)| (name.as_str(), *value == true));
        CATEGORY_MAPPINGS
            .iter()
            .map(|&(name, getter)| (name, getter(&self.categories)))
            .chain(extra)
            .collect()
    }

    /// Get the highest confidence score for this result, or 0.0 without any score
    #[must_use]
    pub fn max_confidence_score(&self) -> f64 {
        self.category_scores.max_score()
    }
}
