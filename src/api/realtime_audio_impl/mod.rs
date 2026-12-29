//! # Realtime over WebRTC
//!
//! WebRTC sessions, and local helpers for audio processing and voice activity detection.

/// Audio processing and effects
pub mod audio_processor;
/// Builder patterns for session creation
pub mod builders;
/// Core client functionality
pub mod client;
/// Configuration structures
pub mod config;
/// G.711 codec
mod g711;
/// Events and audio of a session
pub mod session;
/// Voice activity detection
pub mod vad;
/// Peer connection setup and SDP exchange
mod webrtc;

// Re-export all public items to maintain API compatibility
pub use audio_processor::*;
pub use builders::*;
pub use client::*;
pub use config::*;
pub use session::*;
pub use vad::*;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::realtime::{RealtimeMaxOutputTokens, RealtimeVoice};
    use crate::models::realtime_audio::{
        AudioBuffer, RealtimeAudioModels, VoiceActivityDetectionConfig, WebRtcConnectionState,
    };

    #[test]
    fn test_realtime_audio_api_creation() {
        let api = RealtimeAudioApi::new("test-key".to_string()).unwrap();
        assert_eq!(api.config.sample_rate, 24000);
        assert_eq!(api.config.channels, 1);
    }

    #[test]
    fn test_config_defaults() {
        let config = RealtimeAudioConfig::default();
        assert_eq!(config.sample_rate, 24000);
        assert_eq!(config.channels, 1);
        assert_eq!(config.buffer_size_ms, 20);
        assert!(config.enable_aec);
        assert!(config.enable_noise_suppression);
        assert!(config.enable_agc);
    }

    #[test]
    fn test_session_builder() {
        let config = RealtimeSessionBuilder::gpt_realtime()
            .instructions("You are a helpful assistant")
            .voice(RealtimeVoice::Alloy)
            .max_response_tokens(4096)
            .build();

        assert_eq!(
            config.model.as_deref(),
            Some(RealtimeAudioModels::GPT_REALTIME_2_1)
        );
        assert_eq!(
            config.instructions.as_deref(),
            Some("You are a helpful assistant")
        );
        assert_eq!(
            config.audio.unwrap().output.unwrap().voice,
            Some(RealtimeVoice::Alloy)
        );
        assert_eq!(
            config.max_output_tokens,
            Some(RealtimeMaxOutputTokens::Limit(4096))
        );
    }

    #[test]
    fn test_voice_activity_detector() {
        let config = VoiceActivityDetectionConfig::default();
        let mut vad = VoiceActivityDetector::new(config, 24000);

        // Test with silence
        let silence = AudioBuffer::new(vec![0; 480], 24000, 1); // 20ms of silence
        let result = vad.process(&silence);
        assert!(!result.is_speech);
        assert_eq!(result.confidence, 0.0);

        // Test with loud audio (process twice to build history)
        let loud_audio = AudioBuffer::new(vec![10000; 480], 24000, 1);
        // First process builds history
        let _ = vad.process(&silence);
        // Second process should detect speech against silence baseline
        let result = vad.process(&loud_audio);
        assert!(result.is_speech);
        assert!(result.confidence > 0.0);
    }

    #[test]
    fn test_audio_processor() {
        let mut processor = AudioProcessor::new(24000, 1, true, true, true);
        let mut audio = AudioBuffer::new(vec![50, 2000, -50, -2000], 24000, 1);

        processor.process(&mut audio);

        // Verify noise suppression removed low-amplitude samples
        assert_eq!(audio.samples[0], 0); // Below threshold
        assert_ne!(audio.samples[1], 2000); // Should be modified by AGC
    }

    #[tokio::test]
    async fn a_prepared_session_is_not_connected() {
        let api = RealtimeAudioApi::new("test-key").unwrap();
        let config = RealtimeSessionBuilder::gpt_realtime().build();
        let session = api.create_session(&config).await.unwrap();
        assert_eq!(session.connection_state(), WebRtcConnectionState::New);
        assert_eq!(session.call_id(), None);
        assert_eq!(api.list_sessions().await, std::slice::from_ref(&session.id));

        let event = crate::models::realtime::RealtimeClientEvent::create_response();
        assert!(session.send_event(&event).await.is_err());
        let audio = AudioBuffer::new(vec![0; 480], 24000, 1);
        assert!(session.send_audio(audio).await.is_err());

        api.close_session(&session.id).await.unwrap();
        assert!(!session.is_active());
        assert!(api.get_session(&session.id).await.is_none());
    }
}
