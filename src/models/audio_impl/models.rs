//! # Audio Models
//!
//! Common audio models for the OpenAI Audio API.

/// Common audio models
pub struct AudioModels;

impl AudioModels {
    /// Speech-to-text model for files
    pub const GPT_TRANSCRIBE: &'static str = "gpt-transcribe";

    /// Text-to-speech model (standard quality)
    #[deprecated(
        since = "4.0.0",
        note = "all /v1/audio/speech models shut down on 2027-01-06; use a Realtime model such as gpt-realtime-2.1-mini"
    )]
    pub const TTS_1: &'static str = "tts-1";

    /// Text-to-speech model (high definition quality)
    #[deprecated(
        since = "4.0.0",
        note = "all /v1/audio/speech models shut down on 2027-01-06; use a Realtime model such as gpt-realtime-2.1-mini"
    )]
    pub const TTS_1_HD: &'static str = "tts-1-hd";

    /// Speech-to-text model (Whisper)
    #[deprecated(since = "4.0.0", note = "shuts down on 2027-02-26; use GPT_TRANSCRIBE")]
    pub const WHISPER_1: &'static str = "whisper-1";
}
