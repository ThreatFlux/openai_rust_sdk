//! Model names, and settings of the local voice activity detector
//!
//! The configuration of a session is in [`models::realtime`](crate::models::realtime).

use crate::{De, Ser};

/// Settings of the local [`VoiceActivityDetector`](crate::api::realtime_audio::VoiceActivityDetector)
#[derive(Debug, Clone, Ser, De)]
pub struct VoiceActivityDetectionConfig {
    /// Energy above which audio can be speech, in the unit of
    /// [`AudioBuffer::rms_energy`](super::AudioBuffer::rms_energy): 0 to 32,767 (default: 300).
    /// This isn't the 0 to 1 scale of the server's voice activity detection.
    pub threshold: f32,

    /// Audio to keep from before the speech, in milliseconds (default: 300). The detector doesn't
    /// use it; it is for your own buffering.
    pub prefix_padding_ms: u32,

    /// Length of the silence that ends speech, in milliseconds of audio (default: 200)
    pub silence_duration_ms: u32,
}

/// Real-time audio models
pub struct RealtimeAudioModels;

impl RealtimeAudioModels {
    /// GPT Realtime 2.1 - current speech-to-speech model
    pub const GPT_REALTIME_2_1: &'static str = "gpt-realtime-2.1";

    /// GPT Realtime 2.1 Mini - current compact speech-to-speech model
    pub const GPT_REALTIME_2_1_MINI: &'static str = "gpt-realtime-2.1-mini";

    /// GPT Realtime Translate - streaming speech translation
    pub const GPT_REALTIME_TRANSLATE: &'static str = "gpt-realtime-translate";

    /// GPT Live Transcribe - streaming transcription
    pub const GPT_LIVE_TRANSCRIBE: &'static str = "gpt-live-transcribe";

    /// GPT-4o real-time preview model
    #[deprecated(
        since = "4.0.0",
        note = "shut down on 2026-05-07; use GPT_REALTIME_2_1"
    )]
    pub const GPT_4O_REALTIME_PREVIEW: &'static str = "gpt-4o-realtime-preview";

    /// GPT-4o mini real-time preview model
    #[deprecated(
        since = "4.0.0",
        note = "shut down on 2026-05-07; use GPT_REALTIME_2_1_MINI"
    )]
    pub const GPT_4O_MINI_REALTIME_PREVIEW: &'static str = "gpt-4o-mini-realtime-preview";
}

impl Default for VoiceActivityDetectionConfig {
    fn default() -> Self {
        Self {
            threshold: 300.0,
            prefix_padding_ms: 300,
            silence_duration_ms: 200,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_voice_activity_detection_config() {
        let config = VoiceActivityDetectionConfig::default();
        assert_eq!(config.threshold, 300.0);
        assert_eq!(config.prefix_padding_ms, 300);
        assert_eq!(config.silence_duration_ms, 200);
    }
}
