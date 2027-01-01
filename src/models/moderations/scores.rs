//! Confidence scores for each category

use super::constants::SCORE_MAPPINGS;
use crate::models::shapes::Unmodeled;
use crate::{De, Ser};
use serde_json::{Map, Value};

/// Confidence scores for each category (0.0 to 1.0). `None` if the reply has no score for it.
#[derive(Debug, Clone, Default, PartialEq, Ser, De)]
#[serde(default)]
pub struct CategoryScores {
    /// Hate confidence score
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hate: Option<f64>,

    /// Hate/threatening confidence score
    #[serde(rename = "hate/threatening", skip_serializing_if = "Option::is_none")]
    pub hate_threatening: Option<f64>,

    /// Self-harm confidence score
    #[serde(rename = "self-harm", skip_serializing_if = "Option::is_none")]
    pub self_harm: Option<f64>,

    /// Self-harm/intent confidence score
    #[serde(rename = "self-harm/intent", skip_serializing_if = "Option::is_none")]
    pub self_harm_intent: Option<f64>,

    /// Self-harm/instructions confidence score
    #[serde(
        rename = "self-harm/instructions",
        skip_serializing_if = "Option::is_none"
    )]
    pub self_harm_instructions: Option<f64>,

    /// Sexual confidence score
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sexual: Option<f64>,

    /// Sexual/minors confidence score
    #[serde(rename = "sexual/minors", skip_serializing_if = "Option::is_none")]
    pub sexual_minors: Option<f64>,

    /// Violence confidence score
    #[serde(skip_serializing_if = "Option::is_none")]
    pub violence: Option<f64>,

    /// Violence/graphic confidence score
    #[serde(rename = "violence/graphic", skip_serializing_if = "Option::is_none")]
    pub violence_graphic: Option<f64>,

    /// Harassment confidence score
    #[serde(skip_serializing_if = "Option::is_none")]
    pub harassment: Option<f64>,

    /// Harassment/threatening confidence score
    #[serde(
        rename = "harassment/threatening",
        skip_serializing_if = "Option::is_none"
    )]
    pub harassment_threatening: Option<f64>,

    /// Score of the illicit category
    #[serde(skip_serializing_if = "Option::is_none")]
    pub illicit: Option<f64>,

    /// Score of the illicit category with violence
    #[serde(rename = "illicit/violent", skip_serializing_if = "Option::is_none")]
    pub illicit_violent: Option<f64>,

    /// Score of likely sexual abuse material of children, from the CSAM model
    #[serde(rename = "likely-csam", skip_serializing_if = "Option::is_none")]
    pub likely_csam: Option<f64>,

    /// The same for material made by generative AI, from the CSAM model
    #[serde(rename = "likely-csam/gen-ai", skip_serializing_if = "Option::is_none")]
    pub likely_csam_gen_ai: Option<f64>,

    /// Scores of categories that this crate doesn't know
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

impl CategoryScores {
    /// Get the maximum score across all categories, or 0.0 if there is no score
    #[must_use]
    pub fn max_score(&self) -> f64 {
        self.get_category_scores()
            .into_iter()
            .map(|(_, score)| score)
            .fold(0.0, f64::max)
    }

    /// Get scores above a certain threshold
    #[must_use]
    pub fn scores_above_threshold(&self, threshold: f64) -> Vec<(String, f64)> {
        self.get_category_scores()
            .into_iter()
            .filter(|(_, score)| *score >= threshold)
            .map(|(name, score)| (name.to_string(), score))
            .collect()
    }

    /// Helper method to get all category scores with their names
    pub(super) fn get_category_scores(&self) -> Vec<(&str, f64)> {
        let extra = self.extra.iter();
        let extra = extra.filter_map(|(name, score)| Some((name.as_str(), score.as_f64()?)));
        SCORE_MAPPINGS
            .iter()
            .filter_map(|&(name, getter)| Some((name, getter(self)?)))
            .chain(extra)
            .collect()
    }
}
