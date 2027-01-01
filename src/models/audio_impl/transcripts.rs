//! # Transcript Details
//!
//! Transcription options, usage, speaker labels and stream events.

use crate::models::shapes::Unmodeled;
use crate::models::typed_events::typed_events;
use crate::{De, Ser};
use serde::{self, Deserialize, Serialize};
use serde_json::{Map, Value};

/// Extra data to return with a transcript
#[derive(Debug, Clone, Copy, Ser, De, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
#[non_exhaustive]
pub enum TranscriptionInclude {
    /// Token log probabilities, with the `json` format
    Logprobs,
}

/// How audio is cut into chunks before it is transcribed
#[derive(Debug, Clone, Ser, De, PartialEq)]
#[non_exhaustive]
pub enum AudioChunkingStrategy {
    /// Let the server choose the boundaries
    #[serde(rename = "auto")]
    Auto,
    /// Tune the server's voice activity detection
    #[serde(untagged)]
    ServerVad(TranscriptionVad),
}

/// Settings of the server's voice activity detection
#[derive(Debug, Clone, Default, Ser, De, PartialEq)]
#[serde(tag = "type", rename = "server_vad")]
#[non_exhaustive]
pub struct TranscriptionVad {
    /// Milliseconds of audio to keep before detected speech
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prefix_padding_ms: Option<u32>,
    /// Milliseconds of silence that end a chunk
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub silence_duration_ms: Option<u32>,
    /// Sensitivity from 0 to 1; higher values need louder audio
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub threshold: Option<f64>,
}

impl TranscriptionVad {
    /// Start with the API's defaults
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Set the milliseconds of audio to keep before detected speech
    #[must_use]
    pub const fn with_prefix_padding_ms(mut self, padding: u32) -> Self {
        self.prefix_padding_ms = Some(padding);
        self
    }

    /// Set the milliseconds of silence that end a chunk
    #[must_use]
    pub const fn with_silence_duration_ms(mut self, duration: u32) -> Self {
        self.silence_duration_ms = Some(duration);
        self
    }

    /// Set the sensitivity from 0 to 1
    #[must_use]
    pub const fn with_threshold(mut self, threshold: f64) -> Self {
        self.threshold = Some(threshold);
        self
    }
}

/// A language detected in the audio
#[derive(Debug, Clone, Ser, De, PartialEq, Eq)]
#[non_exhaustive]
pub struct TranscriptionLanguage {
    /// Language code
    pub code: String,
}

/// Log probability of one transcript token
#[derive(Debug, Clone, Ser, De, PartialEq)]
#[non_exhaustive]
pub struct TranscriptionLogprob {
    /// The token
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub token: Option<String>,
    /// Its log probability
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub logprob: Option<f64>,
    /// Its bytes
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bytes: Option<Vec<u8>>,
}

/// What a transcription is billed for
#[derive(Debug, Clone, Ser, De, PartialEq)]
#[serde(tag = "type", rename_all = "lowercase")]
#[non_exhaustive]
pub enum TranscriptionUsage {
    /// Billed by token
    Tokens(TranscriptionTokenUsage),
    /// Billed by audio duration
    Duration {
        /// Seconds of audio
        seconds: f64,
    },
    /// A kind of usage this crate has no variant for
    #[serde(untagged)]
    Other(Unmodeled<Value>),
}

/// Tokens billed for a transcription
#[derive(Debug, Clone, Ser, De, PartialEq)]
#[non_exhaustive]
pub struct TranscriptionTokenUsage {
    /// Tokens in the input
    pub input_tokens: u64,
    /// Tokens in the output
    pub output_tokens: u64,
    /// Input and output tokens together
    pub total_tokens: u64,
    /// Input tokens by kind
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input_token_details: Option<TranscriptionInputTokens>,
}

/// Transcription input tokens by kind
#[derive(Debug, Clone, Ser, De, PartialEq, Eq)]
#[non_exhaustive]
pub struct TranscriptionInputTokens {
    /// Text tokens
    #[serde(default)]
    pub text_tokens: u64,
    /// Audio tokens
    #[serde(default)]
    pub audio_tokens: u64,
}

/// A transcript with speaker labels
#[derive(Debug, Clone, Ser, De)]
#[non_exhaustive]
pub struct DiarizedTranscription {
    /// The whole transcript
    pub text: String,
    /// Duration of the audio in seconds
    pub duration: f64,
    /// The transcript by speaker
    pub segments: Vec<SpeakerSegment>,
    /// What the request is billed for
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage: Option<TranscriptionUsage>,
    /// Fields this crate doesn't model
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

/// What one speaker said without interruption
#[derive(Debug, Clone, Ser, De)]
#[non_exhaustive]
pub struct SpeakerSegment {
    /// Segment ID
    pub id: String,
    /// Start in seconds
    pub start: f64,
    /// End in seconds
    pub end: f64,
    /// Transcript of the segment
    pub text: String,
    /// A known speaker's name, or a letter for others
    pub speaker: String,
    /// Fields this crate doesn't model
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

typed_events! {
    /// One event of a streamed transcription
    TranscriptionStreamEvent {
        /// More transcript text
        TextDelta(TranscriptDelta) = "transcript.text.delta",
        /// A complete segment with its speaker, from the diarization model
        TextSegment(SpeakerSegment) = "transcript.text.segment",
        /// The whole transcript
        TextDone(TranscriptDone) = "transcript.text.done",
    }
}

/// A piece of a streamed transcript
#[derive(Debug, Clone, Ser, De)]
#[non_exhaustive]
pub struct TranscriptDelta {
    /// Text to append
    pub delta: String,
    /// Log probabilities, when the request includes them
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub logprobs: Option<Vec<TranscriptionLogprob>>,
    /// Segment the text belongs to, from the diarization model
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub segment_id: Option<String>,
    /// Fields this crate doesn't model
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

/// The end of a streamed transcript
#[derive(Debug, Clone, Ser, De)]
#[non_exhaustive]
pub struct TranscriptDone {
    /// The whole transcript
    pub text: String,
    /// Languages detected in the audio
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub languages: Option<Vec<TranscriptionLanguage>>,
    /// Log probabilities, when the request includes them
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub logprobs: Option<Vec<TranscriptionLogprob>>,
    /// What the request is billed for
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage: Option<TranscriptionUsage>,
    /// Fields this crate doesn't model
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

typed_events! {
    /// One event of speech streamed with `stream_format` set to `sse`
    SpeechStreamEvent {
        /// A chunk of audio
        AudioDelta(SpeechAudioDelta) = "speech.audio.delta",
        /// The end of the audio
        AudioDone(SpeechAudioDone) = "speech.audio.done",
    }
}

/// A chunk of streamed speech
#[derive(Debug, Clone, Ser, De)]
#[non_exhaustive]
pub struct SpeechAudioDelta {
    /// Base64-encoded audio
    pub audio: String,
    /// Fields this crate doesn't model
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

/// The end of streamed speech
#[derive(Debug, Clone, Ser, De)]
#[non_exhaustive]
pub struct SpeechAudioDone {
    /// Tokens used
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage: Option<SpeechUsage>,
    /// Fields this crate doesn't model
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

/// Tokens used to generate speech
#[derive(Debug, Clone, Ser, De, PartialEq, Eq)]
#[non_exhaustive]
pub struct SpeechUsage {
    /// Tokens in the input
    pub input_tokens: u64,
    /// Tokens in the output
    pub output_tokens: u64,
    /// Input and output tokens together
    pub total_tokens: u64,
}
