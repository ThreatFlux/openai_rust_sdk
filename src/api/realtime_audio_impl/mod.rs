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

    #[test]
    fn the_noise_gate_passes_the_loudest_sample() {
        let mut processor = AudioProcessor::new(24000, 1, false, true, false);
        let mut audio = AudioBuffer::new(vec![i16::MIN, i16::MAX, 1], 24000, 1);
        processor.process(&mut audio);
        assert_eq!(audio.samples, [i16::MIN, i16::MAX, 0]);
    }

    #[tokio::test]
    async fn a_failed_connection_ends_every_stream() {
        let api = RealtimeAudioApi::new("test-key").unwrap();
        let config = RealtimeSessionBuilder::gpt_realtime().build();
        let session = api.create_session(&config).await.unwrap();
        let mut events = session.event_stream().unwrap();
        let mut audio = session.audio_stream().unwrap();
        let mut packets = session.encoded_audio_stream();
        session.shared.set_state(WebRtcConnectionState::Failed);
        let ended = async {
            assert!(events.recv().await.is_none());
            assert!(audio.recv().await.is_none());
            assert!(packets.recv().await.is_none());
            // A stream opened afterwards doesn't wait for audio that can't come either.
            assert!(session.audio_stream().unwrap().recv().await.is_none());
            assert!(session.encoded_audio_stream().recv().await.is_none());
        };
        tokio::time::timeout(std::time::Duration::from_secs(5), ended)
            .await
            .unwrap();
        // It isn't active any more, and the next session takes its place.
        assert_eq!(api.list_sessions().await, [""; 0]);
        api.create_session(&config).await.unwrap();
        assert!(api.get_session(&session.id).await.is_none());
    }

    /// Receive packets with these sequence numbers. Returns the lost and the expected ones
    /// after each.
    fn lost(sequence_numbers: impl IntoIterator<Item = u16>) -> Vec<(u64, u64)> {
        let shared = session::Shared::new(RealtimeWebRtcCodec::Pcmu);
        let receive = |sequence_number| {
            shared.receive_audio(RealtimeAudioPacket {
                payload: vec![0xFF; 160].into(),
                sequence_number,
                timestamp: 0,
            });
            let stats = shared.stats();
            let (lost, expected) = (stats.audio_packets_lost, stats.audio_packets_expected);
            let share = lost as f64 / expected as f64 * 100.0;
            assert!((stats.packet_loss_percentage() - share).abs() < 1e-9);
            (lost, expected)
        };
        sequence_numbers.into_iter().map(receive).collect()
    }

    #[test]
    fn a_repeated_packet_is_not_a_late_one() {
        // 11 comes late, and only the first time counts.
        // Until then, one packet in three is missing, however often the others arrive.
        let (third, none) = ((1, 3), (0, 3));
        assert_eq!(
            lost([10, 12, 10, 12, 11, 11]),
            [(0, 1), third, third, third, none, none]
        );
        assert_eq!(
            lost([u16::MAX, 1, u16::MAX, 0, 0]),
            [(0, 1), third, third, none, none]
        );
        // One from before the first packet wasn't counted as lost.
        assert_eq!(lost([10, 12, 9]), [(0, 1), third, third]);
    }

    #[test]
    fn a_packet_lost_a_round_ago_does_not_come_late() {
        // 1 is lost, then the numbers go round, and this time 1 arrives, twice.
        let round = (2..=u16::MAX).chain([0, 1, 2, 1]);
        let lost = lost(std::iter::once(0).chain(round));
        assert_eq!(lost.last(), Some(&(1, 0x1_0003)));
    }

    /// Send 80 samples of this value, which are half a packet. The writer keeps the packet
    /// or, if it is to fail, returns an error.
    async fn send_half(
        outgoing: &mut session::Outgoing,
        value: i16,
        fail: bool,
        packets: &mut Vec<Vec<u8>>,
    ) -> crate::error::Result<()> {
        let write = |packet| {
            let written = if fail {
                Err(crate::error::OpenAIError::streaming("no connection"))
            } else {
                packets.push(packet);
                Ok(())
            };
            std::future::ready(written)
        };
        let audio = AudioBuffer::new(vec![value; 80], 8000, 1);
        outgoing
            .send(RealtimeWebRtcCodec::Pcmu, &audio, write)
            .await
    }

    #[tokio::test]
    async fn a_failed_call_loses_only_its_own_audio() {
        let (mut outgoing, mut packets) = (session::Outgoing::default(), Vec::new());
        let (first, failed, last) = (i16::MIN, i16::MAX, 0);
        let sent = send_half(&mut outgoing, first, false, &mut packets).await;
        assert!(sent.is_ok());
        let sent = send_half(&mut outgoing, failed, true, &mut packets).await;
        assert!(sent.is_err());
        let sent = send_half(&mut outgoing, last, false, &mut packets).await;
        assert!(sent.is_ok());
        assert_eq!(packets, [[[0x00; 80], [0xFF; 80]].concat()]);
        // The packet took both halves along.
        for value in [failed, failed] {
            let sent = send_half(&mut outgoing, value, false, &mut packets).await;
            assert!(sent.is_ok());
        }
        assert_eq!(packets[1..], [[0x80; 160]]);
    }

    #[tokio::test]
    async fn a_session_that_closes_while_audio_waits_takes_none_of_it() {
        let api = RealtimeAudioApi::new("test-key").unwrap();
        let config = RealtimeSessionBuilder::gpt_realtime().build();
        let session = api.create_session(&config).await.unwrap();
        session.shared.set_state(WebRtcConnectionState::Connected);
        // Both together don't fill a packet, so nothing is written that could fail.
        let audio = |length| AudioBuffer::new(vec![1000; length], 8000, 1);
        session.send_audio(audio(80)).await.unwrap();

        let earlier_call = session.audio_track.outgoing.lock().await;
        let mut waiting = Box::pin(session.send_audio(audio(40)));
        assert!(futures::poll!(waiting.as_mut()).is_pending());
        session.close().await.unwrap();
        drop(earlier_call);
        assert!(waiting.await.is_err());
        let outgoing = session.audio_track.outgoing.lock().await;
        assert_eq!(outgoing.rest.samples, [1000; 80]);
        drop(outgoing);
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
