#![allow(clippy::pedantic, clippy::nursery)]
//! # Real-time Audio API Tests
//!
//! Comprehensive tests for the WebRTC-based real-time audio API

use openai_rust_sdk::api::realtime_audio::{
    AudioProcessor, RealtimeAudioApi, RealtimeAudioConfig, RealtimeSessionBuilder,
    VoiceActivityDetector,
};
use openai_rust_sdk::models::realtime::*;
use openai_rust_sdk::models::realtime_audio::*;
use serde_json::json;

mod common;
use common::{TEST_API_KEY, test_serialization_only, test_serialization_round_trip};

#[tokio::test]
async fn test_realtime_audio_api_creation() {
    let api = RealtimeAudioApi::new(TEST_API_KEY).unwrap();

    // Test that the API is created with default config
    assert_eq!(api.config.sample_rate, 24000);
    assert_eq!(api.config.channels, 1);
    assert_eq!(api.config.buffer_size_ms, 20);
    assert!(api.config.enable_aec);
    assert!(api.config.enable_noise_suppression);
    assert!(api.config.enable_agc);
}

#[tokio::test]
async fn test_custom_config_creation() {
    let custom_config = RealtimeAudioConfig {
        sample_rate: 48000,
        channels: 2,
        buffer_size_ms: 10,
        enable_aec: false,
        enable_noise_suppression: false,
        enable_agc: false,
        ..Default::default()
    };

    let api = RealtimeAudioApi::new_with_config(TEST_API_KEY, custom_config.clone()).unwrap();
    assert_eq!(api.config.sample_rate, 48000);
    assert_eq!(api.config.channels, 2);
    assert_eq!(api.config.buffer_size_ms, 10);
    assert!(!api.config.enable_aec);
}

#[test]
fn test_session_request_builder() {
    let config = RealtimeSessionBuilder::gpt_realtime()
        .instructions("Test instructions")
        .voice(RealtimeVoice::Cedar)
        .max_response_tokens(2048)
        .build();

    assert_eq!(
        serde_json::to_value(RealtimeSessionParams::from(config)).unwrap(),
        json!({
            "type": "realtime",
            "model": RealtimeAudioModels::GPT_REALTIME_2_1,
            "instructions": "Test instructions",
            "audio": {"output": {"voice": "cedar"}},
            "max_output_tokens": 2048
        })
    );
}

#[test]
fn test_session_config_defaults() {
    // Only what the caller sets is sent, so an update leaves the rest of a session alone.
    let config = RealtimeSessionParams::from(RealtimeSessionConfig::default());
    assert_eq!(
        serde_json::to_value(config).unwrap(),
        json!({"type": "realtime"})
    );
}

#[test]
fn test_audio_buffer_operations() {
    // Test mono audio buffer
    let mono_samples = vec![100, -200, 300, -400, 500];
    let mono_buffer = AudioBuffer::new(mono_samples.clone(), 24000, 1);

    assert_eq!(mono_buffer.samples, mono_samples);
    assert_eq!(mono_buffer.sample_rate, 24000);
    assert_eq!(mono_buffer.channels, 1);
    assert_eq!(mono_buffer.frame_count(), 5);
    assert!(mono_buffer.duration_seconds() > 0.0);

    let mono_converted = mono_buffer.to_mono();
    assert_eq!(mono_converted, mono_samples);

    let energy = mono_buffer.rms_energy();
    assert!(energy > 0.0);

    // Test stereo audio buffer
    let stereo_samples = vec![100, -100, 200, -200, 300, -300];
    let stereo_buffer = AudioBuffer::new(stereo_samples, 24000, 2);

    assert_eq!(stereo_buffer.channels, 2);
    assert_eq!(stereo_buffer.frame_count(), 3);

    let stereo_to_mono = stereo_buffer.to_mono();
    assert_eq!(stereo_to_mono.len(), 3);
    assert_eq!(stereo_to_mono[0], 0); // (100 + (-100)) / 2
    assert_eq!(stereo_to_mono[1], 0); // (200 + (-200)) / 2
    assert_eq!(stereo_to_mono[2], 0); // (300 + (-300)) / 2

    // No channels at all count as one.
    let no_channels = AudioBuffer::new(vec![1, 2], 24_000, 0);
    assert_eq!(no_channels.to_mono(), [1, 2]);
    assert_eq!(no_channels.frame_count(), 2);
}

#[test]
fn test_voice_activity_detector() {
    let config = VoiceActivityDetectionConfig {
        threshold: 0.5,
        prefix_padding_ms: 300,
        silence_duration_ms: 500,
    };

    let mut vad = VoiceActivityDetector::new(config, 24000);

    // Test with silence
    let silence = AudioBuffer::new(vec![0; 480], 24000, 1);
    let result = vad.process(&silence);
    assert!(!result.is_speech);
    assert_eq!(result.confidence, 0.0);

    // Test with speech-like audio (process silence first to build baseline)
    let _ = vad.process(&silence);
    let speech = AudioBuffer::new(vec![10000; 480], 24000, 1);
    let result = vad.process(&speech);
    assert!(result.is_speech);
    assert!(result.confidence > 0.0);
    assert!(result.energy > 0.0);

    // Test state persistence
    assert!(vad.is_speaking());
}

#[test]
fn speech_ends_after_enough_silent_audio() {
    let config = VoiceActivityDetectionConfig::default();
    let mut detector = VoiceActivityDetector::new(config, 24_000);
    // 20 ms each
    let buffer = |level: i16| AudioBuffer::new(vec![level; 480], 24_000, 1);
    // Speech counts from the first buffer on, for as long as it lasts.
    for _ in 0..500 {
        let result = detector.process(&buffer(5000));
        assert!(result.is_speech);
        assert_eq!(result.confidence, 1.0);
    }
    // 200 ms of silence are a pause, and more ends the speech, however fast the audio comes in.
    for _ in 0..10 {
        let result = detector.process(&buffer(0));
        assert!(result.is_speech);
        assert_eq!(result.confidence, 0.0);
    }
    assert!(!detector.process(&buffer(0)).is_speech);
    // Quiet noise isn't speech, nor is louder noise that hardly rises above the background.
    assert!(!detector.process(&buffer(200)).is_speech);
    for _ in 0..100 {
        detector.process(&buffer(290));
    }
    assert!(!detector.process(&buffer(570)).is_speech);
    let faint = detector.process(&buffer(600));
    assert!(faint.is_speech && (0.5..0.6).contains(&faint.confidence));
}

#[test]
fn test_audio_processor() {
    let mut processor = AudioProcessor::new(24000, 1, true, true, true);
    let mut audio = AudioBuffer::new(vec![50, 2000, -50, -2000, 100], 24000, 1);

    let original_energy = audio.rms_energy();
    processor.process(&mut audio);

    // Verify that processing occurred
    // Note: The exact values depend on the processing algorithms
    assert_eq!(audio.samples[0], 0); // Should be noise-gated (below threshold)
    assert_ne!(audio.samples[1], 2000); // Should be modified by AGC
    assert_eq!(audio.samples[2], 0); // Should be noise-gated

    // Energy should have changed due to processing
    let processed_energy = audio.rms_energy();
    assert_ne!(original_energy, processed_energy);
}

#[test]
fn test_realtime_event_serialization() {
    let event = RealtimeClientEvent::update_session(RealtimeSessionConfig::default());

    test_serialization_only(&event);
}

#[test]
fn test_conversation_item_creation() {
    let item = RealtimeItem::message(
        RealtimeRole::User,
        vec![
            RealtimeContent::text("Hello, world!"),
            RealtimeContent::audio([0, 1]),
        ],
    );

    assert_eq!(item.id(), None);
    assert_eq!(
        serde_json::to_value(&item).unwrap(),
        json!({
            "type": "message",
            "role": "user",
            "content": [
                {"type": "input_text", "text": "Hello, world!"},
                {"type": "input_audio", "audio": "AAE="}
            ]
        })
    );
    test_serialization_round_trip(&item);
}

#[test]
fn test_webrtc_stats_default() {
    let stats = WebRtcStats::default();

    assert_eq!(stats.connection_state, WebRtcConnectionState::New);
    assert_eq!(stats.audio_bytes_sent, 0);
    assert_eq!(stats.audio_bytes_received, 0);
    assert_eq!(stats.audio_packets_sent, 0);
    assert_eq!(stats.audio_packets_received, 0);
    assert_eq!(stats.audio_packets_lost, 0);
    assert!(stats.round_trip_time_ms.is_none());
    assert!(stats.jitter_ms.is_none());
    assert!(stats.connected_at.is_none());
}

#[test]
fn test_voice_and_format_serialization() {
    // Test voice serialization
    let voices = [
        RealtimeVoice::Alloy,
        RealtimeVoice::Ash,
        RealtimeVoice::Ballad,
        RealtimeVoice::Coral,
        RealtimeVoice::Echo,
        RealtimeVoice::Sage,
        RealtimeVoice::Shimmer,
        RealtimeVoice::Verse,
        RealtimeVoice::Marin,
        RealtimeVoice::Cedar,
    ];

    for voice in voices {
        test_serialization_round_trip(&voice);
        let name = serde_json::to_value(&voice).unwrap();
        assert_eq!(RealtimeVoice::from(name.as_str().unwrap()), voice);
    }

    // Test audio format serialization
    let formats = [
        RealtimeAudioFormat::pcm(),
        RealtimeAudioFormat::Pcmu,
        RealtimeAudioFormat::Pcma,
    ];

    for format in formats {
        test_serialization_round_trip(&format);
    }
}

#[test]
fn test_response_config_builder() {
    let params = RealtimeResponseParams::new()
        .with_output_modalities([RealtimeModality::Audio])
        .with_instructions("Respond briefly")
        .with_tool_choice(RealtimeToolChoice::None)
        .with_max_output_tokens(1024);

    assert_eq!(
        serde_json::to_value(params).unwrap(),
        json!({
            "output_modalities": ["audio"],
            "instructions": "Respond briefly",
            "tool_choice": "none",
            "max_output_tokens": 1024
        })
    );
}

#[test]
fn test_error_handling() {
    let error: RealtimeError = serde_json::from_value(json!({
        "type": "invalid_request_error",
        "code": "invalid_value",
        "message": "Invalid session configuration",
        "param": "session.audio.input.turn_detection",
        "event_id": "evt-123"
    }))
    .unwrap();

    assert_eq!(error.error_type.as_deref(), Some("invalid_request_error"));
    assert_eq!(
        error.param.as_deref(),
        Some("session.audio.input.turn_detection")
    );
    assert_eq!(error.event_id.as_deref(), Some("evt-123"));
    assert_eq!(
        error.to_string(),
        "Invalid session configuration (invalid_value)"
    );
}

#[tokio::test]
async fn test_session_state_transitions() {
    let states = [
        WebRtcConnectionState::New,
        WebRtcConnectionState::Connecting,
        WebRtcConnectionState::Connected,
        WebRtcConnectionState::Disconnected,
        WebRtcConnectionState::Failed,
        WebRtcConnectionState::Closed,
    ];

    for state in states {
        // Test that all states are properly handled
        match state {
            WebRtcConnectionState::New => assert_eq!(state, WebRtcConnectionState::New),
            WebRtcConnectionState::Connecting => {
                assert_eq!(state, WebRtcConnectionState::Connecting)
            }
            WebRtcConnectionState::Connected => assert_eq!(state, WebRtcConnectionState::Connected),
            WebRtcConnectionState::Disconnected => {
                assert_eq!(state, WebRtcConnectionState::Disconnected)
            }
            WebRtcConnectionState::Failed => assert_eq!(state, WebRtcConnectionState::Failed),
            WebRtcConnectionState::Closed => assert_eq!(state, WebRtcConnectionState::Closed),
        }
    }
}

#[test]
fn test_audio_models_constants() {
    assert_eq!(RealtimeAudioModels::GPT_REALTIME_2_1, "gpt-realtime-2.1");
    assert_eq!(
        RealtimeAudioModels::GPT_REALTIME_2_1_MINI,
        "gpt-realtime-2.1-mini"
    );
    assert_eq!(
        RealtimeAudioModels::GPT_REALTIME_TRANSLATE,
        "gpt-realtime-translate"
    );
}

#[test]
fn test_vad_config_defaults() {
    let config = VoiceActivityDetectionConfig::default();

    assert_eq!(config.threshold, 300.0);
    assert_eq!(config.prefix_padding_ms, 300);
    assert_eq!(config.silence_duration_ms, 200);
}

// Integration test helper functions
mod test_helpers {
    use super::*;

    pub fn create_test_audio_buffer(
        duration_ms: u32,
        sample_rate: u32,
        amplitude: i16,
    ) -> AudioBuffer {
        let samples_count = (duration_ms * sample_rate / 1000) as usize;
        let samples = vec![amplitude; samples_count];
        AudioBuffer::new(samples, sample_rate, 1)
    }

    pub fn create_test_session_config() -> RealtimeSessionConfig {
        RealtimeSessionConfig::new()
            .with_output_modalities([RealtimeModality::Audio])
            .with_audio_formats(RealtimeAudioFormat::pcm(), RealtimeAudioFormat::pcm())
            .with_turn_detection(
                RealtimeServerVad::new()
                    .with_threshold(0.5)
                    .with_prefix_padding_ms(300_u32)
                    .with_silence_duration_ms(500_u32),
            )
    }
}

#[test]
fn test_helper_functions() {
    use test_helpers::*;

    let audio = create_test_audio_buffer(100, 24000, 1000);
    assert_eq!(audio.sample_rate, 24000);
    assert_eq!(audio.channels, 1);
    assert!(audio.samples.iter().all(|&s| s == 1000));

    let config = create_test_session_config();
    assert_eq!(
        serde_json::to_value(config.audio.unwrap().input).unwrap(),
        json!({
            "format": {"type": "audio/pcm", "rate": 24000},
            "turn_detection": {
                "type": "server_vad",
                "threshold": 0.5,
                "prefix_padding_ms": 300,
                "silence_duration_ms": 500
            }
        })
    );
}

#[test]
fn one_language_and_several_replace_each_other() {
    let several = || RealtimeTranscription::new().with_languages(vec!["de".into(), "en".into()]);
    let one = several().with_language("fr");
    assert_eq!(
        serde_json::to_value(&one).unwrap(),
        json!({"language": "fr"})
    );
    let several = one.with_languages(several().languages.unwrap());
    let sent = json!({"languages": ["de", "en"]});
    assert_eq!(serde_json::to_value(several).unwrap(), sent);
}
