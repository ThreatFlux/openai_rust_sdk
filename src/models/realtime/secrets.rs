//! Client secrets, calls and the older session endpoints

use super::audio::{RealtimeTranscription, RealtimeTurnDetection, RealtimeVoice};
use super::session::{
    RealtimeMaxOutputTokens, RealtimeSessionInfo, RealtimeSessionParams, RealtimeTracing,
    RealtimeTruncation,
};
use super::tools::{RealtimeModality, RealtimeTool};
use crate::models::shapes::{Change, Unmodeled};
use crate::models::wire::{object, settings};
use crate::{De, Ser};
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::fmt;

/// Expiration configuration for an ephemeral Realtime client secret.
#[derive(Debug, Clone, PartialEq, Eq, Ser, De)]
pub struct ClientSecretExpiration {
    /// The expiration anchor. Currently this must be `created_at`.
    #[serde(default = "default_created_at")]
    pub anchor: String,
    /// Lifetime in seconds, between 10 and 7200.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seconds: Option<u64>,
}

impl Default for ClientSecretExpiration {
    fn default() -> Self {
        Self {
            anchor: default_created_at(),
            seconds: None,
        }
    }
}

impl ClientSecretExpiration {
    /// Expire this many seconds after creation
    #[must_use]
    pub fn seconds(seconds: u64) -> Self {
        Self {
            anchor: default_created_at(),
            seconds: Some(seconds),
        }
    }
}

/// Return the only currently supported expiration anchor.
fn default_created_at() -> String {
    "created_at".to_owned()
}

/// Request to create an ephemeral Realtime client secret.
#[derive(Debug, Clone, PartialEq, Ser, De, Default)]
pub struct RealtimeClientSecretRequest {
    /// Optional expiration configuration.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expires_after: Option<ClientSecretExpiration>,
    /// Realtime or transcription session configuration.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub session: Option<RealtimeSessionParams>,
}

impl RealtimeClientSecretRequest {
    /// Create a request for a session configuration, typed or as JSON.
    #[must_use]
    pub fn new(session: impl Into<RealtimeSessionParams>) -> Self {
        Self {
            expires_after: None,
            session: Some(session.into()),
        }
    }

    /// Set the ephemeral key lifetime in seconds.
    #[must_use]
    pub fn with_expiration_seconds(mut self, seconds: u64) -> Self {
        self.expires_after = Some(ClientSecretExpiration::seconds(seconds));
        self
    }
}

/// Response from the Realtime client-secret endpoint.
#[derive(Clone, PartialEq, Ser, De)]
pub struct RealtimeClientSecretResponse {
    /// Ephemeral client secret value.
    pub value: String,
    /// Unix expiration timestamp.
    pub expires_at: u64,
    /// Session configuration returned by the service.
    pub session: RealtimeSessionInfo,
}

impl fmt::Debug for RealtimeClientSecretResponse {
    /// Leaves out the secret, so that it doesn't end up in logs
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RealtimeClientSecretResponse")
            .field("expires_at", &self.expires_at)
            .field("session", &self.session)
            .finish_non_exhaustive()
    }
}

/// A call created from a WebRTC offer
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct RealtimeCall {
    /// Call ID, such as `rtc_1234`, for hanging up or for a WebSocket to the same call.
    /// Missing if the reply had no `Location` header.
    pub call_id: Option<String>,
    /// The server's SDP answer
    pub sdp: String,
}

/// Current REST request for a transcription session.
#[derive(Debug, Clone, Ser, De, Default)]
pub struct RealtimeTranscriptionSessionRequest {
    /// Server VAD configuration, or null to disable it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub turn_detection: Option<Value>,
    /// Input audio noise reduction configuration.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub input_audio_noise_reduction: Option<Value>,
    /// Audio encoding (`pcm16`, `g711_ulaw`, or `g711_alaw`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub input_audio_format: Option<String>,
    /// Optional transcription model/language/prompt configuration.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub input_audio_transcription: Option<Value>,
    /// Additional fields to include, such as transcription logprobs.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub include: Option<Vec<String>>,
}

/// Ephemeral secret returned for a transcription session.
#[derive(Clone, PartialEq, Eq, Ser, De)]
pub struct RealtimeSessionClientSecret {
    /// Ephemeral token.
    pub value: String,
    /// Unix expiration timestamp.
    pub expires_at: u64,
}

impl fmt::Debug for RealtimeSessionClientSecret {
    /// Leaves out the secret, so that it doesn't end up in logs
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RealtimeSessionClientSecret")
            .field("expires_at", &self.expires_at)
            .finish_non_exhaustive()
    }
}

/// Response from the transcription-session endpoint.
#[derive(Debug, Clone, Ser, De, Default)]
pub struct RealtimeTranscriptionSessionResponse {
    /// Ephemeral client secret.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub client_secret: Option<RealtimeSessionClientSecret>,
    /// Session expiration timestamp.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<u64>,
    /// Any server fields added over time.
    #[serde(flatten)]
    pub extra: Unmodeled<HashMap<String, Value>>,
}

settings! {
    /// Request for `/v1/realtime/sessions`, in the older session format.
    ///
    /// OpenAI keeps the endpoint for existing integrations. New ones create a client
    /// secret from a [`RealtimeSessionConfig`](super::RealtimeSessionConfig).
    RealtimeSessionRequest {
        /// Model
        model: String => with_model,
        /// Speech and text, or text only
        modalities: Vec<RealtimeModality> => with_modalities,
        /// System instructions
        instructions: String => with_instructions,
        /// Voice
        voice: RealtimeVoice => with_voice,
        /// Encoding of the input: `pcm16`, `g711_ulaw` or `g711_alaw`
        input_audio_format: String => with_input_audio_format,
        /// Encoding of the output: `pcm16`, `g711_ulaw` or `g711_alaw`
        output_audio_format: String => with_output_audio_format,
        /// Speed from `0.25` to `1.5`
        speed: f64 => with_speed,
        /// Functions. The older format has no MCP tools.
        tools: Vec<RealtimeTool> => with_tools,
        /// `auto`, `none`, `required` or a function
        tool_choice: String => with_tool_choice,
        /// Sampling temperature from `0.6` to `1.2`
        temperature: f64 => with_temperature,
        /// Limit for the output tokens of one response
        max_response_output_tokens: RealtimeMaxOutputTokens => with_max_response_output_tokens,
        /// What happens when the conversation outgrows the model's context
        truncation: RealtimeTruncation => with_truncation,
        @nullable {
            /// Transcription of the input
            input_audio_transcription: RealtimeTranscription
                => with_input_audio_transcription, without_input_audio_transcription,
            /// Turn detection
            turn_detection: RealtimeTurnDetection => with_turn_detection, without_turn_detection,
            /// Tracing
            tracing: RealtimeTracing => with_tracing, without_tracing,
        }
    }
}

object! {
    /// Reply of `/v1/realtime/sessions`
    @secret RealtimeSessionResponse {
        @optional {
            /// Client secret for a client application
            client_secret: RealtimeSessionClientSecret,
            /// Session ID
            id: String,
            /// Object type, always `realtime.session`
            object: String,
            /// Unix time at which the session ends
            expires_at: i64,
            /// Model
            model: String,
        }
    }
}
