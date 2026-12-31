//! Realtime translation: speech in, translated speech and transcripts out

use super::audio::RealtimeNoiseReduction;
use super::secrets::ClientSecretExpiration;
use super::server_events::{RealtimeErrorEvent, RealtimeSimpleEvent, decode_audio};
use crate::models::wire::{object, settings};

use crate::error::Result;
use crate::models::shapes::{Change, Unmodeled};
use crate::models::typed_events::typed_events;
use crate::{De, Ser};
use base64::Engine as _;
use serde_json::{Map, Value};

settings! {
    /// Transcription of the source language
    RealtimeTranslationTranscription {
        /// Transcription model. Required.
        model: String => with_model,
    }
}

settings! {
    /// Settings of the source audio
    RealtimeTranslationInput {
        @nullable {
            /// Transcripts in the source language, off by default
            transcription: RealtimeTranslationTranscription => with_transcription, without_transcription,
            /// Noise reduction, off by default
            noise_reduction: RealtimeNoiseReduction => with_noise_reduction, without_noise_reduction,
        }
    }
}

settings! {
    /// Settings of the translated audio
    RealtimeTranslationOutput {
        /// Target language, such as `es`
        language: String => with_language,
    }
}

settings! {
    /// Audio settings of a translation session
    RealtimeTranslationAudio {
        /// Source audio
        input: RealtimeTranslationInput => with_input,
        /// Translated audio
        output: RealtimeTranslationOutput => with_output,
    }
}

settings! {
    /// Configuration of a translation session. The model can't change once it is set.
    RealtimeTranslationConfig {
        /// Translation model, such as `gpt-realtime-translate`
        model: String => with_model,
        /// Audio settings
        audio: RealtimeTranslationAudio => with_audio,
    }
}

impl RealtimeTranslationConfig {
    /// Translate into this language
    #[must_use]
    pub fn with_language(mut self, language: impl Into<String>) -> Self {
        let audio = self.audio.get_or_insert_default();
        audio.output.get_or_insert_default().language = Some(language.into());
        self
    }

    /// Also transcribe the source language with this model
    #[must_use]
    pub fn with_source_transcription(mut self, model: impl Into<String>) -> Self {
        let audio = self.audio.get_or_insert_default();
        audio.input.get_or_insert_default().transcription =
            Change::Set(RealtimeTranslationTranscription::new().with_model(model));
        self
    }
}

/// Request for a client secret of a translation session
#[derive(Debug, Clone, PartialEq, Ser)]
#[non_exhaustive]
pub struct RealtimeTranslationSecretRequest {
    /// Lifetime of the secret
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expires_after: Option<ClientSecretExpiration>,
    /// The session. Its model is required.
    pub session: RealtimeTranslationConfig,
}

impl RealtimeTranslationSecretRequest {
    /// Create a request for a session
    #[must_use]
    pub const fn new(session: RealtimeTranslationConfig) -> Self {
        Self {
            expires_after: None,
            session,
        }
    }

    /// Set the lifetime of the secret, from 10 to 7200 seconds
    #[must_use]
    pub fn with_expiration_seconds(mut self, seconds: u64) -> Self {
        self.expires_after = Some(ClientSecretExpiration::seconds(seconds));
        self
    }
}

object! {
    /// A translation session as the server reports it
    RealtimeTranslationSession {
        /// Session ID
        id: String,
        @optional {
            /// Session type, always `translation`
            #[serde(rename = "type")]
            session_type: String,
            /// Unix time at which the session ends
            expires_at: i64,
            /// Translation model
            model: String,
            /// Audio settings
            audio: RealtimeTranslationAudio,
        }
    }
}

object! {
    /// A client secret of a translation session
    @secret RealtimeTranslationSecret {
        /// The secret, for use in a client application
        value: crate::models::shapes::Secret,
        /// Unix time at which it expires
        expires_at: i64,
        /// The session it opens
        session: RealtimeTranslationSession,
    }
}

/// An event for a translation session
#[derive(Debug, Clone, PartialEq, Ser, De)]
#[serde(tag = "type")]
#[non_exhaustive]
pub enum RealtimeTranslationClientEvent {
    /// Change the language, transcription or noise reduction
    #[serde(rename = "session.update")]
    SessionUpdate {
        /// Fields to change. Leave the model out.
        session: Box<RealtimeTranslationConfig>,
    },
    /// Add source audio
    #[serde(rename = "session.input_audio_buffer.append")]
    InputAudioBufferAppend {
        /// Base64 PCM16 audio at 24 kHz, mono, little-endian
        audio: String,
    },
    /// Translate what is left, then close. Keep reading until `session.closed`.
    #[serde(rename = "session.close")]
    SessionClose,
    /// An event this SDK doesn't model, as JSON with its `type`
    #[serde(untagged)]
    Other(Unmodeled<Value>),
}

impl RealtimeTranslationClientEvent {
    /// Change the language, transcription or noise reduction
    #[must_use]
    pub fn update_session(session: RealtimeTranslationConfig) -> Self {
        Self::SessionUpdate {
            session: Box::new(session),
        }
    }

    /// Add raw PCM16 audio at 24 kHz, mono, little-endian
    pub fn append_audio(audio: impl AsRef<[u8]>) -> Self {
        Self::InputAudioBufferAppend {
            audio: base64::engine::general_purpose::STANDARD.encode(audio),
        }
    }
}

object! {
    /// A translation session was created or changed
    RealtimeTranslationSessionEvent {
        /// The session
        session: RealtimeTranslationSession,
        @optional {
            /// Event ID
            event_id: String,
        }
    }
}

object! {
    /// New transcript text. Append it as it is, without adding spaces.
    RealtimeTranslationTranscriptDelta {
        /// The text
        delta: String,
        @optional {
            /// Event ID
            event_id: String,
            /// Position in the source audio, in milliseconds
            elapsed_ms: u64,
        }
    }
}

object! {
    /// New translated audio. Its length varies.
    RealtimeTranslationAudioDelta {
        /// Base64 audio
        delta: String,
        @optional {
            /// Event ID
            event_id: String,
            /// Sample rate in hertz
            sample_rate: u32,
            /// Number of channels
            channels: u16,
            /// Encoding, always `pcm16`
            format: String,
            /// Position in the source audio, in milliseconds
            elapsed_ms: u64,
        }
    }
}

impl RealtimeTranslationAudioDelta {
    /// Decode the audio
    ///
    /// # Errors
    ///
    /// Returns an error if `delta` isn't base64.
    pub fn audio(&self) -> Result<Vec<u8>> {
        decode_audio(&self.delta)
    }
}

typed_events! {
    /// An event of a translation session
    RealtimeTranslationServerEvent {
        /// Something went wrong
        Error(RealtimeErrorEvent) = "error",
        /// The session is open
        SessionCreated(RealtimeTranslationSessionEvent) = "session.created",
        /// The configuration changed
        SessionUpdated(RealtimeTranslationSessionEvent) = "session.updated",
        /// The session is closed and everything was sent
        SessionClosed(RealtimeSimpleEvent) = "session.closed",
        /// New text in the source language
        InputTranscriptDelta(RealtimeTranslationTranscriptDelta) =
            "session.input_transcript.delta",
        /// New text in the target language
        OutputTranscriptDelta(RealtimeTranslationTranscriptDelta) =
            "session.output_transcript.delta",
        /// New audio in the target language
        OutputAudioDelta(RealtimeTranslationAudioDelta) = "session.output_audio.delta",
    }
}
