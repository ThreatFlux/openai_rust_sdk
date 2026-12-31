//! Audio settings of Realtime sessions

use crate::models::shapes::{Change, Unmodeled, string_enum};
use crate::models::wire::settings;
use crate::{De, Ser};
use serde_json::{Map, Value};

/// Encoding of the audio sent or received
///
/// All formats are mono. `pcm` is 16-bit little-endian at 24 kHz, and the G.711
/// formats run at 8 kHz.
#[derive(Debug, Clone, PartialEq, Eq, Ser, De)]
#[serde(tag = "type")]
#[non_exhaustive]
pub enum RealtimeAudioFormat {
    /// PCM16, little-endian
    #[serde(rename = "audio/pcm")]
    Pcm {
        /// Sample rate in hertz. The API supports `24000`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        rate: Option<u32>,
    },
    /// G.711 μ-law
    #[serde(rename = "audio/pcmu")]
    Pcmu,
    /// G.711 A-law
    #[serde(rename = "audio/pcma")]
    Pcma,
    /// A format this SDK doesn't model
    #[serde(untagged)]
    Other(Unmodeled<Value>),
}

impl RealtimeAudioFormat {
    /// PCM16 at 24 kHz, the API's default
    #[must_use]
    pub const fn pcm() -> Self {
        Self::Pcm { rate: Some(24_000) }
    }
}

/// Voice of the model
///
/// The voice can't change any more once the model has spoken in a session. OpenAI
/// recommends `Marin` and `Cedar` for best quality.
#[derive(Debug, Clone, PartialEq, Eq, Ser, De)]
#[serde(rename_all = "lowercase")]
#[non_exhaustive]
pub enum RealtimeVoice {
    /// Alloy
    Alloy,
    /// Ash
    Ash,
    /// Ballad
    Ballad,
    /// Coral
    Coral,
    /// Echo
    Echo,
    /// Sage
    Sage,
    /// Shimmer
    Shimmer,
    /// Verse
    Verse,
    /// Marin
    Marin,
    /// Cedar
    Cedar,
    /// A custom voice of your organization
    #[serde(untagged)]
    Custom {
        /// Voice ID, such as `voice_1234`
        id: String,
    },
    /// A built-in voice this SDK has no variant for
    #[serde(untagged)]
    Other(String),
}

impl RealtimeVoice {
    /// Use a custom voice by its ID
    pub fn custom(id: impl Into<String>) -> Self {
        Self::Custom { id: id.into() }
    }
}

impl From<&str> for RealtimeVoice {
    fn from(name: &str) -> Self {
        match name {
            "alloy" => Self::Alloy,
            "ash" => Self::Ash,
            "ballad" => Self::Ballad,
            "coral" => Self::Coral,
            "echo" => Self::Echo,
            "sage" => Self::Sage,
            "shimmer" => Self::Shimmer,
            "verse" => Self::Verse,
            "marin" => Self::Marin,
            "cedar" => Self::Cedar,
            other => Self::Other(other.to_string()),
        }
    }
}

string_enum! {
    /// Kind of microphone that noise reduction is tuned for
    pub enum RealtimeNoiseReductionType {
        /// Close microphones, such as headsets
        NearField = "near_field",
        /// Distant microphones, such as those of laptops and conference rooms
        FarField = "far_field",
    }

    /// How quickly semantic turn detection takes a turn as finished
    pub enum RealtimeEagerness {
        /// Wait longest for the user to go on
        Low = "low",
        /// The default behavior
        Medium = "medium",
        /// Respond quickly
        High = "high",
        /// Let the API choose, currently the same as `Medium`
        Auto = "auto",
    }

    /// How long `gpt-realtime-whisper` waits before it emits text
    pub enum RealtimeTranscriptionDelay {
        /// Shortest wait
        Minimal = "minimal",
        /// Short wait
        Low = "low",
        /// Medium wait
        Medium = "medium",
        /// Long wait
        High = "high",
        /// Longest wait, for the best accuracy
        Xhigh = "xhigh",
    }
}

settings! {
    /// Noise reduction of the input audio, applied before turn detection and the model
    RealtimeNoiseReduction {
        /// Kind of microphone. Required when noise reduction is configured.
        r#type: RealtimeNoiseReductionType => with_type,
        /// Strength of the suppression, `1.0` when left out
        strength: f64 => with_strength,
    }
}

impl From<RealtimeNoiseReductionType> for RealtimeNoiseReduction {
    fn from(noise_type: RealtimeNoiseReductionType) -> Self {
        Self::new().with_type(noise_type)
    }
}

settings! {
    /// Transcription of the input audio. It runs apart from the voice model, so the
    /// text may differ from what the model heard.
    RealtimeTranscription {
        /// Transcription model, such as `gpt-live-transcribe` or `gpt-transcribe`
        model: String => with_model,
        /// ISO-639-1 language code, for models that take a single hint. It replaces `languages`.
        language: String => with_language [after forget_languages],
        /// Possible languages, for `gpt-transcribe` and `gpt-live-transcribe`. They replace
        /// `language`.
        languages: Vec<String> => with_languages [after forget_languages],
        /// Words or phrases to listen for, for `gpt-transcribe` and `gpt-live-transcribe`
        keywords: Vec<String> => with_keywords,
        /// Context of the recording, such as its topic
        prompt: String => with_prompt,
        /// Wait before text is emitted, for `gpt-realtime-whisper`
        delay: RealtimeTranscriptionDelay => with_delay,
    }
}

impl RealtimeTranscription {
    /// Forget the languages, because the API takes only one of the two fields
    fn forget_languages(&mut self) {
        self.language = None;
        self.languages = None;
    }
}

impl From<&str> for RealtimeTranscription {
    fn from(model: &str) -> Self {
        Self::new().with_model(model)
    }
}

settings! {
    /// Turn detection by volume
    RealtimeServerVad {
        /// Activation threshold from `0.0` to `1.0`, `0.5` by default
        threshold: f64 => with_threshold,
        /// Audio kept from before the detected speech, `300` ms by default
        prefix_padding_ms: u32 => with_prefix_padding_ms,
        /// Silence that ends a turn, `500` ms by default
        silence_duration_ms: u32 => with_silence_duration_ms,
        /// Whether the end of a turn starts a response
        create_response: bool => with_create_response,
        /// Whether speech interrupts a running response
        interrupt_response: bool => with_interrupt_response,
        @nullable {
            /// Silence after which the model speaks up on its own
            idle_timeout_ms: u32 => with_idle_timeout_ms, without_idle_timeout,
        }
    }
}

settings! {
    /// Turn detection by a model that judges whether the user has finished
    RealtimeSemanticVad {
        /// How quickly a turn is taken as finished
        eagerness: RealtimeEagerness => with_eagerness,
        /// Whether the end of a turn starts a response
        create_response: bool => with_create_response,
        /// Whether speech interrupts a running response
        interrupt_response: bool => with_interrupt_response,
    }
}

/// How the server finds the end of the user's turn
#[derive(Debug, Clone, PartialEq, Ser, De)]
#[serde(tag = "type")]
#[non_exhaustive]
pub enum RealtimeTurnDetection {
    /// By volume
    #[serde(rename = "server_vad")]
    ServerVad(RealtimeServerVad),
    /// By meaning
    #[serde(rename = "semantic_vad")]
    SemanticVad(RealtimeSemanticVad),
    /// A kind this SDK doesn't model
    #[serde(untagged)]
    Other(Unmodeled<Value>),
}

impl From<RealtimeServerVad> for RealtimeTurnDetection {
    fn from(settings: RealtimeServerVad) -> Self {
        Self::ServerVad(settings)
    }
}

impl From<RealtimeSemanticVad> for RealtimeTurnDetection {
    fn from(settings: RealtimeSemanticVad) -> Self {
        Self::SemanticVad(settings)
    }
}

settings! {
    /// Settings of the audio sent to the model
    RealtimeAudioInput {
        /// Encoding of the audio
        format: RealtimeAudioFormat => with_format,
        @nullable {
            /// Transcription of the audio, off by default
            transcription: RealtimeTranscription => with_transcription, without_transcription,
            /// Noise reduction, off by default
            noise_reduction: RealtimeNoiseReduction => with_noise_reduction, without_noise_reduction,
            /// Turn detection. Without it, send `input_audio_buffer.commit` and
            /// `response.create` to end a turn.
            turn_detection: RealtimeTurnDetection => with_turn_detection, without_turn_detection,
        }
    }
}

settings! {
    /// Settings of the audio spoken by the model
    RealtimeAudioOutput {
        /// Encoding of the audio
        format: RealtimeAudioFormat => with_format,
        /// Voice
        voice: RealtimeVoice => with_voice,
        /// Speed from `0.25` to `1.5`, where `1.0` is normal. Changes only between turns.
        speed: f64 => with_speed,
    }
}

settings! {
    /// Audio settings of a session or response
    RealtimeAudio {
        /// Audio sent to the model
        input: RealtimeAudioInput => with_input,
        /// Audio spoken by the model
        output: RealtimeAudioOutput => with_output,
    }
}
