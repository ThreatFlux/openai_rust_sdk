//! # Custom Voices
//!
//! Custom voices and the consent recordings behind them.

use crate::models::shapes::Unmodeled;
use crate::{De, Ser};
use serde::{self, Deserialize, Serialize};
use serde_json::{Map, Value};

/// How a custom voice was created
#[derive(Debug, Clone, Ser, De, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum VoiceSource {
    /// From a recording of a consenting speaker
    AudioSample,
    /// From a text description
    Prompt,
    /// A source this crate has no variant for
    #[serde(untagged)]
    Other(String),
}

/// A custom voice
#[derive(Debug, Clone, Ser, De)]
#[non_exhaustive]
pub struct CustomVoice {
    /// Voice ID; use it with [`Voice::custom`](super::Voice::custom)
    pub id: String,
    /// Object type (`audio.voice`)
    pub object: String,
    /// How the voice was created
    #[serde(rename = "type")]
    pub source: VoiceSource,
    /// Name of the voice
    pub name: String,
    /// Unix timestamp of its creation
    pub created_at: u64,
    /// Description the voice was made from, if it is stored
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt: Option<String>,
    /// Fields this crate doesn't model
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

/// Request for a voice made from a text description.
///
/// Such voices work in the Live API, not in Realtime or speech generation.
#[derive(Debug, Clone, Ser, De)]
#[serde(tag = "type", rename = "prompt")]
#[non_exhaustive]
pub struct CreateVoiceFromPromptRequest {
    /// Name of the voice
    pub name: String,
    /// Description of the voice
    pub prompt: String,
    /// Text to speak while the voice is made
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub script_hint: Option<String>,
    /// Voice creation model; defaults to `auto`
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
}

impl CreateVoiceFromPromptRequest {
    /// Describe a new voice
    pub fn new(name: impl Into<String>, prompt: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            prompt: prompt.into(),
            script_hint: None,
            model: None,
        }
    }

    /// Set the text to speak while the voice is made
    #[must_use]
    pub fn with_script_hint(mut self, script: impl Into<String>) -> Self {
        self.script_hint = Some(script.into());
        self
    }

    /// Set the voice creation model
    #[must_use]
    pub fn with_model(mut self, model: impl Into<String>) -> Self {
        self.model = Some(model.into());
        self
    }
}

/// A recording of a speaker's consent to a custom voice
#[derive(Debug, Clone, Ser, De)]
#[non_exhaustive]
pub struct VoiceConsent {
    /// Consent ID
    pub id: String,
    /// Object type (`audio.voice_consent`)
    pub object: String,
    /// Label of the recording
    pub name: String,
    /// BCP 47 language tag of the consent phrase
    pub language: String,
    /// Unix timestamp of the upload
    pub created_at: u64,
    /// Fields this crate doesn't model
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

/// A page of consent recordings
#[derive(Debug, Clone, Ser, De)]
#[non_exhaustive]
pub struct VoiceConsentList {
    /// Object type (`list`)
    pub object: String,
    /// The recordings
    pub data: Vec<VoiceConsent>,
    /// ID of the first recording
    #[serde(default)]
    pub first_id: Option<String>,
    /// ID of the last recording; pass it as `after` for the next page
    #[serde(default)]
    pub last_id: Option<String>,
    /// Whether another page follows
    pub has_more: bool,
}

/// Confirmation that a voice or consent recording was deleted
#[derive(Debug, Clone, Ser, De)]
#[non_exhaustive]
pub struct VoiceDeletion {
    /// ID of the deleted object
    pub id: String,
    /// Object type
    pub object: String,
    /// Whether it was deleted
    pub deleted: bool,
}
