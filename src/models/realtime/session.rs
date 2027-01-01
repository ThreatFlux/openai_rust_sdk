//! Configuration of Realtime sessions

use super::audio::{
    RealtimeAudio, RealtimeAudioFormat, RealtimeTranscription, RealtimeTurnDetection, RealtimeVoice,
};
use super::tools::{RealtimeModality, RealtimeReasoningEffort, RealtimeTool, RealtimeToolChoice};
use crate::models::shapes::{Change, Unmodeled};
use crate::models::wire::{object, settings};
use crate::{De, Ser};
use serde_json::{Map, Value};
use std::collections::HashMap;

/// Limit for the output tokens of one response, tool calls included
#[derive(Debug, Clone, Copy, PartialEq, Eq, Ser, De)]
#[non_exhaustive]
pub enum RealtimeMaxOutputTokens {
    /// As many as the model allows. This is the default.
    #[serde(rename = "inf")]
    Unlimited,
    /// Up to this many, between 1 and 4096
    #[serde(untagged)]
    Limit(u32),
}

impl From<u32> for RealtimeMaxOutputTokens {
    fn from(limit: u32) -> Self {
        Self::Limit(limit)
    }
}

settings! {
    /// Labels of a session's trace in the Traces Dashboard
    RealtimeTracingConfig {
        /// Name of the trace
        workflow_name: String => with_workflow_name,
        /// Group for filtering
        group_id: String => with_group_id,
        /// Any further data for filtering
        metadata: Map<String, Value> => with_metadata,
    }
}

/// Whether a session writes a trace. Once it does, that can't change any more.
#[derive(Debug, Clone, PartialEq, Ser, De)]
#[non_exhaustive]
pub enum RealtimeTracing {
    /// Trace with default labels
    #[serde(rename = "auto")]
    Auto,
    /// Trace with your own labels
    #[serde(untagged)]
    Config(RealtimeTracingConfig),
    /// A setting this SDK doesn't model
    #[serde(untagged)]
    Other(Unmodeled<Value>),
}

settings! {
    /// Token limits of the conversation
    RealtimeTokenLimits {
        /// Most tokens in the conversation after the instructions and tools
        post_instructions: u32 => with_post_instructions,
    }
}

/// Keeps a share of the conversation when it outgrows the model's context
#[derive(Debug, Clone, PartialEq, Ser, De)]
#[serde(tag = "type", rename = "retention_ratio")]
#[non_exhaustive]
pub struct RealtimeRetentionRatio {
    /// Share of the tokens after the instructions to keep, from `0.0` to `1.0`.
    /// Dropping more at once makes truncation, and so cache misses, rarer.
    pub retention_ratio: f64,
    /// Token limits, the model's own by default
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub token_limits: Option<RealtimeTokenLimits>,
}

impl RealtimeRetentionRatio {
    /// Keep this share of the conversation
    #[must_use]
    pub const fn new(retention_ratio: f64) -> Self {
        Self {
            retention_ratio,
            token_limits: None,
        }
    }

    /// Truncate once the conversation has more than this many tokens after the instructions
    #[must_use]
    pub fn with_post_instructions_limit(mut self, tokens: u32) -> Self {
        self.token_limits = Some(RealtimeTokenLimits::new().with_post_instructions(tokens));
        self
    }
}

/// What happens when the conversation outgrows the model's context
#[derive(Debug, Clone, PartialEq, Ser, De)]
#[serde(rename_all = "lowercase")]
#[non_exhaustive]
pub enum RealtimeTruncation {
    /// Drop the oldest messages. This is the default.
    Auto,
    /// Fail with an error
    Disabled,
    /// Drop the oldest messages down to a share of the conversation
    #[serde(untagged)]
    RetentionRatio(RealtimeRetentionRatio),
    /// A setting this SDK doesn't model
    #[serde(untagged)]
    Other(Unmodeled<Value>),
}

settings! {
    /// Settings of reasoning models, such as `gpt-realtime-2.1`
    RealtimeReasoning {
        /// How much the model thinks before it answers
        effort: RealtimeReasoningEffort => with_effort,
    }
}

impl From<RealtimeReasoningEffort> for RealtimeReasoning {
    fn from(effort: RealtimeReasoningEffort) -> Self {
        Self::new().with_effort(effort)
    }
}

settings! {
    /// A prompt template stored with OpenAI.
    ///
    /// The field is part of the published API, but OpenAI shut stored prompts down on
    /// 2026-11-30. Send `instructions` instead.
    RealtimePrompt {
        /// ID of the template. Required.
        id: String => with_id,
        /// Version of the template
        version: String => with_version,
        /// Values for the template's variables
        variables: HashMap<String, Value> => with_variables,
    }
}

settings! {
    /// Configuration of a session in which the model takes part.
    ///
    /// Use it to open a call, to create a client secret, and with
    /// [`RealtimeClientEvent::update_session`](super::RealtimeClientEvent::update_session).
    /// In an update, only the fields that are set change.
    RealtimeSessionConfig {
        /// Speech or text, speech by default
        output_modalities: Vec<RealtimeModality> => with_output_modalities,
        /// Model, such as `gpt-realtime-2.1`. Can't change during a session.
        model: String => with_model,
        /// System instructions
        instructions: String => with_instructions,
        /// Audio settings
        audio: RealtimeAudio => with_audio,
        /// Extra data to receive, such as `item.input_audio_transcription.logprobs`
        include: Vec<String> => with_include,
        /// Tools
        tools: Vec<RealtimeTool> => with_tools,
        /// How the model chooses tools
        tool_choice: RealtimeToolChoice => with_tool_choice,
        /// Whether the model may call several tools at once. Reasoning models only.
        parallel_tool_calls: bool => with_parallel_tool_calls,
        /// Reasoning settings
        reasoning: RealtimeReasoning => with_reasoning,
        /// Limit for the output tokens of one response
        max_output_tokens: RealtimeMaxOutputTokens => with_max_output_tokens,
        /// What happens when the conversation outgrows the model's context
        truncation: RealtimeTruncation => with_truncation,
        @nullable {
            /// Tracing, off by default
            tracing: RealtimeTracing => with_tracing, without_tracing,
            /// Stored prompt template. OpenAI shut these down on 2026-11-30: send `instructions`.
            prompt: RealtimePrompt => with_prompt, without_prompt,
        }
    }
}

impl RealtimeSessionConfig {
    /// Speak with this voice
    #[must_use]
    pub fn with_voice(self, voice: impl Into<RealtimeVoice>) -> Self {
        self.edit_audio(|audio| audio.output.get_or_insert_default().voice = Some(voice.into()))
    }

    /// Speak at this speed, from `0.25` to `1.5`
    #[must_use]
    pub fn with_speed(self, speed: f64) -> Self {
        self.edit_audio(|audio| audio.output.get_or_insert_default().speed = Some(speed))
    }

    /// Use these formats for the audio sent and received
    #[must_use]
    pub fn with_audio_formats(
        self,
        input: RealtimeAudioFormat,
        output: RealtimeAudioFormat,
    ) -> Self {
        self.edit_audio(|audio| {
            audio.input.get_or_insert_default().format = Some(input);
            audio.output.get_or_insert_default().format = Some(output);
        })
    }

    /// Transcribe the user's audio
    #[must_use]
    pub fn with_input_transcription(self, value: impl Into<RealtimeTranscription>) -> Self {
        self.edit_audio(|audio| {
            audio.input.get_or_insert_default().transcription = Change::Set(value.into());
        })
    }

    /// Find the end of the user's turn this way
    #[must_use]
    pub fn with_turn_detection(self, value: impl Into<RealtimeTurnDetection>) -> Self {
        self.edit_audio(|audio| {
            audio.input.get_or_insert_default().turn_detection = Change::Set(value.into());
        })
    }

    /// Turn detection off: end each turn yourself with `input_audio_buffer.commit` and
    /// `response.create`
    #[must_use]
    pub fn without_turn_detection(self) -> Self {
        self.edit_audio(|audio| {
            audio.input.get_or_insert_default().turn_detection = Change::Clear;
        })
    }

    /// Change the audio settings, keeping the rest of them
    fn edit_audio(mut self, edit: impl FnOnce(&mut RealtimeAudio)) -> Self {
        edit(self.audio.get_or_insert_default());
        self
    }
}

settings! {
    /// Configuration of a session that only transcribes audio
    RealtimeTranscriptionSessionConfig {
        /// Audio settings, of which only the input applies
        audio: RealtimeAudio => with_audio,
        /// Extra data to receive, such as `item.input_audio_transcription.logprobs`
        include: Vec<String> => with_include,
    }
}

impl RealtimeTranscriptionSessionConfig {
    /// Transcribe with a model or with further settings.
    ///
    /// `gpt-live-transcribe` doesn't support turn detection, which has to be turned off
    /// with [`without_turn_detection`](Self::without_turn_detection).
    #[must_use]
    pub fn transcribe(transcription: impl Into<RealtimeTranscription>) -> Self {
        let mut config = Self::new();
        let audio = config.audio.get_or_insert_default();
        audio.input.get_or_insert_default().transcription = Change::Set(transcription.into());
        config
    }

    /// Turn detection off: end each turn yourself with `input_audio_buffer.commit`
    #[must_use]
    pub fn without_turn_detection(mut self) -> Self {
        let audio = self.audio.get_or_insert_default();
        audio.input.get_or_insert_default().turn_detection = Change::Clear;
        self
    }
}

/// Configuration of either kind of session
#[derive(Debug, Clone, PartialEq, Ser, De)]
#[serde(tag = "type")]
#[non_exhaustive]
pub enum RealtimeSessionParams {
    /// The model takes part
    #[serde(rename = "realtime")]
    Realtime(Box<RealtimeSessionConfig>),
    /// Audio is only transcribed
    #[serde(rename = "transcription")]
    Transcription(Box<RealtimeTranscriptionSessionConfig>),
    /// A session as raw JSON
    #[serde(untagged)]
    Other(Unmodeled<Value>),
}

impl From<RealtimeSessionConfig> for RealtimeSessionParams {
    fn from(config: RealtimeSessionConfig) -> Self {
        Self::Realtime(Box::new(config))
    }
}

impl From<RealtimeTranscriptionSessionConfig> for RealtimeSessionParams {
    fn from(config: RealtimeTranscriptionSessionConfig) -> Self {
        Self::Transcription(Box::new(config))
    }
}

impl From<Value> for RealtimeSessionParams {
    fn from(config: Value) -> Self {
        Self::Other(config.into())
    }
}

/// A session as the server reports it
#[derive(Debug, Clone, PartialEq, Ser, De)]
#[non_exhaustive]
pub struct RealtimeSessionInfo {
    /// Session ID, such as `sess_1234`
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// Object type, `realtime.session` or `realtime.transcription_session`
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub object: Option<String>,
    /// Unix time at which the session ends
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<i64>,
    /// Effective configuration
    #[serde(flatten)]
    pub config: RealtimeSessionParams,
}

object! {
    /// A conversation
    RealtimeConversation {
        @optional {
            /// Conversation ID
            id: String,
            /// Object type, always `realtime.conversation`
            object: String,
        }
    }
}
