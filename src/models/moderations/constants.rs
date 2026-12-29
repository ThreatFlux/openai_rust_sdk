//! Constants and mappings for moderation categories

use super::{CategoryGetter, CategoryScores, ModerationCategories, ScoreGetter};

/// Mapping of category names to their getter functions
pub const CATEGORY_MAPPINGS: &[(&str, CategoryGetter)] = &[
    ("hate", |c| c.hate),
    ("hate/threatening", |c| c.hate_threatening),
    ("self-harm", |c| c.self_harm),
    ("self-harm/intent", |c| c.self_harm_intent),
    ("self-harm/instructions", |c| c.self_harm_instructions),
    ("sexual", |c| c.sexual),
    ("sexual/minors", |c| c.sexual_minors),
    ("violence", |c| c.violence),
    ("violence/graphic", |c| c.violence_graphic),
    ("harassment", |c| c.harassment),
    ("harassment/threatening", |c| c.harassment_threatening),
    ("illicit", |c| c.illicit),
    ("illicit/violent", |c| c.illicit_violent),
    ("likely-csam", |c| c.likely_csam.unwrap_or_default()),
    ("likely-csam/gen-ai", |c| {
        c.likely_csam_gen_ai.unwrap_or_default()
    }),
];

/// Mapping of category names to their score getter functions
pub const SCORE_MAPPINGS: &[(&str, ScoreGetter)] = &[
    ("hate", |s| s.hate),
    ("hate/threatening", |s| s.hate_threatening),
    ("self-harm", |s| s.self_harm),
    ("self-harm/intent", |s| s.self_harm_intent),
    ("self-harm/instructions", |s| s.self_harm_instructions),
    ("sexual", |s| s.sexual),
    ("sexual/minors", |s| s.sexual_minors),
    ("violence", |s| s.violence),
    ("violence/graphic", |s| s.violence_graphic),
    ("harassment", |s| s.harassment),
    ("harassment/threatening", |s| s.harassment_threatening),
    ("illicit", |s| s.illicit),
    ("illicit/violent", |s| s.illicit_violent),
    ("likely-csam", |s| s.likely_csam.unwrap_or_default()),
    ("likely-csam/gen-ai", |s| {
        s.likely_csam_gen_ai.unwrap_or_default()
    }),
];

/// Common moderation models
pub struct ModerationModels;

impl ModerationModels {
    /// Current moderation model, for text and images. The API default.
    pub const OMNI_LATEST: &'static str = "omni-moderation-latest";

    /// Dated snapshot of the current moderation model.
    pub const OMNI_2024_09_26: &'static str = "omni-moderation-2024-09-26";

    /// Detects sexual abuse material of children in a single image. For approved
    /// organizations only.
    pub const OMNI_CSAM_LATEST: &'static str = "omni-moderation-csam-latest";

    /// Stable text-only moderation model
    #[deprecated(since = "4.0.0", note = "shut down on 2025-10-27; use OMNI_LATEST")]
    pub const STABLE: &'static str = "text-moderation-stable";

    /// Latest text-only moderation model
    #[deprecated(since = "4.0.0", note = "shut down on 2025-10-27; use OMNI_LATEST")]
    pub const LATEST: &'static str = "text-moderation-latest";
}

/// Safety threshold presets for interpreting confidence scores
pub struct SafetyThresholds;

impl SafetyThresholds {
    /// Conservative threshold - flags content with lower confidence scores
    pub const CONSERVATIVE: f64 = 0.1;

    /// Moderate threshold - balanced approach
    pub const MODERATE: f64 = 0.3;

    /// Permissive threshold - only flags content with high confidence scores
    pub const PERMISSIVE: f64 = 0.7;
}
