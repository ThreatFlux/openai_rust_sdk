//! Models of content provenance checks

use crate::models::shapes::Unmodeled;
use crate::{De, Ser};
use serde::{self, Deserialize, Serialize};
use serde_json::{Map, Value};

/// Which OpenAI provenance signals an image or audio file carries.
///
/// A missing signal doesn't prove that a file wasn't generated: metadata can be
/// stripped, a watermark degraded, and other companies' models aren't covered.
#[derive(Debug, Clone, Ser, De)]
#[non_exhaustive]
pub struct ContentProvenanceCheck {
    /// Object type (`content_provenance_check`)
    pub object: String,
    /// Unix timestamp of the check
    pub created_at: u64,
    /// One result per signal that applies: C2PA and SynthID for images, SynthID for audio
    pub results: Vec<ProvenanceResult>,
    /// Fields this crate doesn't model
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

impl ContentProvenanceCheck {
    /// Whether any supported signal was detected
    #[must_use]
    pub fn is_detected(&self) -> bool {
        self.results.iter().any(|result| {
            let outcome = match result {
                ProvenanceResult::C2pa(result) => &result.outcome,
                ProvenanceResult::SynthId(result) => &result.outcome,
                ProvenanceResult::Other(result) => return result["outcome"] == "detected",
            };
            *outcome == ProvenanceOutcome::Detected
        })
    }
}

/// The result for one provenance signal
#[derive(Debug, Clone, Ser, De)]
#[serde(tag = "type")]
#[non_exhaustive]
pub enum ProvenanceResult {
    /// C2PA metadata
    #[serde(rename = "c2pa")]
    C2pa(C2paResult),
    /// SynthID watermark
    #[serde(rename = "synthid")]
    SynthId(SynthIdResult),
    /// A signal this crate has no variant for, with its complete JSON
    #[serde(untagged)]
    Other(Unmodeled<Value>),
}

/// What a file's C2PA metadata says
#[derive(Debug, Clone, Ser, De)]
#[non_exhaustive]
pub struct C2paResult {
    /// Whether a supported signal was found
    pub outcome: ProvenanceOutcome,
    /// Validation status of the manifest
    pub validation_state: C2paValidationState,
    /// Issuer of the manifest
    #[serde(default)]
    pub issuer: Option<String>,
    /// Model that made the content
    #[serde(default)]
    pub model: Option<String>,
    /// When the content was made
    #[serde(default)]
    pub generated_at: Option<String>,
}

/// What a file's SynthID watermark says
#[derive(Debug, Clone, Ser, De)]
#[non_exhaustive]
pub struct SynthIdResult {
    /// Whether a supported watermark was found
    pub outcome: ProvenanceOutcome,
    /// Model that made the content
    #[serde(default)]
    pub model: Option<String>,
    /// When the content was made
    #[serde(default)]
    pub generated_at: Option<String>,
}

/// Whether a provenance signal was found
#[derive(Debug, Clone, Ser, De, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum ProvenanceOutcome {
    /// The signal was found
    Detected,
    /// The signal was not found
    NotDetected,
    /// A value this crate has no variant for
    #[serde(untagged)]
    Other(String),
}

/// Validation status of a C2PA manifest
#[derive(Debug, Clone, Ser, De, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum C2paValidationState {
    /// Valid and signed by a trusted issuer
    Trusted,
    /// Valid
    Valid,
    /// Invalid
    Invalid,
    /// The file has no manifest
    NotPresent,
    /// A value this crate has no variant for
    #[serde(untagged)]
    Other(String),
}
