//! # Audio API Types
//!
//! Core types and enums for the OpenAI Audio API including voices,
//! audio formats, and transcription options.

use crate::{De, Ser};
use serde::{self, Deserialize, Serialize};

/// Available voices for text-to-speech
#[derive(Debug, Clone, Ser, De, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
#[non_exhaustive]
pub enum Voice {
    /// Alloy voice - balanced and natural
    Alloy,
    /// Echo voice - deep and resonant
    Echo,
    /// Fable voice - expressive and storytelling
    Fable,
    /// Onyx voice - authoritative and deep
    Onyx,
    /// Nova voice - bright and energetic
    Nova,
    /// Shimmer voice - warm and friendly
    Shimmer,
    /// Ash voice
    Ash,
    /// Ballad voice
    Ballad,
    /// Coral voice
    Coral,
    /// Sage voice
    Sage,
    /// Verse voice
    Verse,
    /// Marin voice
    Marin,
    /// Cedar voice
    Cedar,
    /// A custom voice; see [`Voice::custom`]
    #[serde(untagged)]
    Custom {
        /// Voice ID, for example `voice_1234`
        id: String,
    },
}

impl Voice {
    /// Every built-in voice
    pub const BUILT_IN: [Self; 13] = [
        Self::Alloy,
        Self::Ash,
        Self::Ballad,
        Self::Coral,
        Self::Echo,
        Self::Fable,
        Self::Onyx,
        Self::Nova,
        Self::Sage,
        Self::Shimmer,
        Self::Verse,
        Self::Marin,
        Self::Cedar,
    ];

    /// Use a custom voice by its ID
    pub fn custom(id: impl Into<String>) -> Self {
        Self::Custom { id: id.into() }
    }
}

/// Writes the name of a built-in voice, or the ID of a custom one
impl std::fmt::Display for Voice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Alloy => "alloy",
            Self::Ash => "ash",
            Self::Ballad => "ballad",
            Self::Coral => "coral",
            Self::Echo => "echo",
            Self::Fable => "fable",
            Self::Onyx => "onyx",
            Self::Nova => "nova",
            Self::Sage => "sage",
            Self::Shimmer => "shimmer",
            Self::Verse => "verse",
            Self::Marin => "marin",
            Self::Cedar => "cedar",
            Self::Custom { id } => id,
        })
    }
}

/// How streamed speech is framed
#[derive(Debug, Clone, Copy, Ser, De, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
#[non_exhaustive]
pub enum SpeechStreamFormat {
    /// Server-sent events; not available for `tts-1` and `tts-1-hd`
    Sse,
    /// Raw audio
    Audio,
}

/// Audio output formats
#[derive(Debug, Clone, Ser, De, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum AudioFormat {
    /// MP3 audio format (default)
    Mp3,
    /// Opus audio format - optimized for internet streaming
    Opus,
    /// AAC audio format - optimized for digital audio compression
    Aac,
    /// FLAC audio format - lossless compression
    Flac,
    /// WAV audio format - uncompressed
    Wav,
    /// PCM audio format - raw audio data
    Pcm,
}

crate::impl_enum_display! {
    AudioFormat {
        Mp3 => "mp3",
        Opus => "opus",
        Aac => "aac",
        Flac => "flac",
        Wav => "wav",
        Pcm => "pcm",
    }
}

/// Transcription output formats
#[derive(Debug, Clone, Ser, De, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
#[non_exhaustive]
pub enum TranscriptionFormat {
    /// JSON format with metadata (default)
    Json,
    /// Plain text format
    Text,
    /// `SubRip` (SRT) subtitle format
    Srt,
    /// `WebVTT` subtitle format
    Vtt,
    /// Verbose JSON with timestamps of the segments. Those of the words need the granularity
    /// `word` as well.
    #[serde(rename = "verbose_json")]
    VerboseJson,
    /// JSON with speaker labels, from the diarization model
    #[serde(rename = "diarized_json")]
    DiarizedJson,
}

/// Timestamp granularity for transcriptions
#[derive(Debug, Clone, Ser, De)]
#[serde(rename_all = "lowercase")]
pub enum TimestampGranularity {
    /// Word-level timestamps
    Word,
    /// Segment-level timestamps
    Segment,
}
