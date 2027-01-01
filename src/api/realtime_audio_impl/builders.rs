//! # Real-time Audio Builders
//!
//! Builder patterns for creating real-time audio sessions.

use crate::models::realtime::{RealtimeSessionConfig, RealtimeVoice};
use crate::models::realtime_audio::RealtimeAudioModels;

/// Builder for the common settings of a session
///
/// [`RealtimeSessionConfig`] has builder methods for all settings.
#[derive(Debug, Clone)]
pub struct RealtimeSessionBuilder {
    /// The configuration so far
    config: RealtimeSessionConfig,
}

impl RealtimeSessionBuilder {
    /// Create a new session builder
    pub fn new(model: impl Into<String>) -> Self {
        Self {
            config: RealtimeSessionConfig::new().with_model(model),
        }
    }

    /// Use GPT Realtime 2.1
    #[must_use]
    pub fn gpt_realtime() -> Self {
        Self::new(RealtimeAudioModels::GPT_REALTIME_2_1)
    }

    /// Use GPT Realtime 2.1 Mini
    #[must_use]
    pub fn gpt_realtime_mini() -> Self {
        Self::new(RealtimeAudioModels::GPT_REALTIME_2_1_MINI)
    }

    /// Use GPT-4o real-time model
    #[must_use]
    #[deprecated(
        since = "4.0.0",
        note = "gpt-4o-realtime-preview shut down on 2026-05-07; use gpt_realtime"
    )]
    #[allow(deprecated)]
    pub fn gpt_4o_realtime() -> Self {
        Self::new(RealtimeAudioModels::GPT_4O_REALTIME_PREVIEW)
    }

    /// Use GPT-4o mini real-time model
    #[must_use]
    #[deprecated(
        since = "4.0.0",
        note = "gpt-4o-mini-realtime-preview shut down on 2026-05-07; use gpt_realtime_mini"
    )]
    #[allow(deprecated)]
    pub fn gpt_4o_mini_realtime() -> Self {
        Self::new(RealtimeAudioModels::GPT_4O_MINI_REALTIME_PREVIEW)
    }

    /// Start from another configuration, keeping the model if it has none
    #[must_use]
    pub fn config(mut self, config: RealtimeSessionConfig) -> Self {
        let model = config.model.clone().or(self.config.model);
        self.config = config;
        self.config.model = model;
        self
    }

    /// Set instructions
    #[must_use]
    pub fn instructions(mut self, instructions: impl Into<String>) -> Self {
        self.config = self.config.with_instructions(instructions);
        self
    }

    /// Set voice
    #[must_use]
    pub fn voice(mut self, voice: RealtimeVoice) -> Self {
        self.config = self.config.with_voice(voice);
        self
    }

    /// Set max response tokens
    #[must_use]
    pub fn max_response_tokens(mut self, tokens: u32) -> Self {
        self.config = self.config.with_max_output_tokens(tokens);
        self
    }

    /// Build the configuration
    #[must_use]
    pub fn build(self) -> RealtimeSessionConfig {
        self.config
    }
}
