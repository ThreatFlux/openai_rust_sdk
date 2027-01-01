//! # Real-time Audio Configuration
//!
//! Configuration structures for the Real-time Audio API.

use crate::models::realtime_audio::VoiceActivityDetectionConfig;
use std::time::Duration;
use webrtc::peer_connection::RTCIceServer;

/// Codec of the audio on a WebRTC connection
///
/// OpenAI's published SDP answer accepts Opus, G.711 μ-law and G.711 A-law.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RealtimeWebRtcCodec {
    /// G.711 μ-law at 8 kHz. The SDK converts from and to PCM. Speech has telephone
    /// quality; use a WebSocket for 24 kHz PCM.
    #[default]
    Pcmu,
    /// G.711 A-law at 8 kHz, converted like `Pcmu`
    Pcma,
    /// Opus at 48 kHz, for the best quality. The SDK has no Opus codec, so you encode and
    /// decode the frames yourself: see
    /// [`RealtimeSession::send_encoded_audio`](super::session::RealtimeSession::send_encoded_audio)
    /// and [`RealtimeSession::encoded_audio_stream`](super::session::RealtimeSession::encoded_audio_stream).
    Opus,
}

/// Configuration for real-time audio API
#[derive(Clone)]
pub struct RealtimeAudioConfig {
    /// ICE servers for WebRTC connection
    pub ice_servers: Vec<RTCIceServer>,

    /// Local UDP addresses to bind (default: every IPv4 interface)
    pub local_addrs: Vec<String>,

    /// Codec of the audio (default: G.711 μ-law)
    pub codec: RealtimeWebRtcCodec,

    /// Audio sample rate of your own audio processing (default: 24000 Hz)
    pub sample_rate: u32,

    /// Audio channels (default: 1 for mono)
    pub channels: u16,

    /// Buffer size of your own audio processing (default: 20 ms). The session doesn't use it.
    pub buffer_size_ms: u32,

    /// Settings for a [`VoiceActivityDetector`](super::vad::VoiceActivityDetector) of your own.
    /// The session doesn't use them. The server's detection is a session setting.
    pub vad_config: VoiceActivityDetectionConfig,

    /// How long connecting may take (default: 30 seconds)
    pub connection_timeout: Duration,

    /// Reconnection attempts. The SDK doesn't reconnect by itself, so this is for your own use.
    pub max_reconnect_attempts: u32,

    /// Echo cancellation in your own audio processing. The session sends audio as it is.
    pub enable_aec: bool,

    /// Noise suppression in an [`AudioProcessor`](super::audio_processor::AudioProcessor) of your
    /// own. The session doesn't apply it.
    pub enable_noise_suppression: bool,

    /// Automatic gain control in an `AudioProcessor` of your own. The session doesn't apply it.
    pub enable_agc: bool,
}

/// Shows only the addresses of the ICE servers, not their user names and passwords
impl std::fmt::Debug for RealtimeAudioConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let servers: Vec<_> = self.ice_servers.iter().map(|server| &server.urls).collect();
        f.debug_struct("RealtimeAudioConfig")
            .field("ice_servers", &servers)
            .field("local_addrs", &self.local_addrs)
            .field("codec", &self.codec)
            .field("sample_rate", &self.sample_rate)
            .field("channels", &self.channels)
            .field("buffer_size_ms", &self.buffer_size_ms)
            .field("vad_config", &self.vad_config)
            .field("connection_timeout", &self.connection_timeout)
            .field("max_reconnect_attempts", &self.max_reconnect_attempts)
            .field("enable_aec", &self.enable_aec)
            .field("enable_noise_suppression", &self.enable_noise_suppression)
            .field("enable_agc", &self.enable_agc)
            .finish()
    }
}

impl Default for RealtimeAudioConfig {
    fn default() -> Self {
        Self {
            ice_servers: vec![RTCIceServer {
                urls: vec!["stun:stun.l.google.com:19302".to_owned()],
                ..Default::default()
            }],
            local_addrs: vec!["0.0.0.0:0".to_owned()],
            codec: RealtimeWebRtcCodec::default(),
            sample_rate: 24000,
            channels: 1,
            buffer_size_ms: 20,
            vad_config: VoiceActivityDetectionConfig::default(),
            connection_timeout: Duration::from_secs(30),
            max_reconnect_attempts: 3,
            enable_aec: true,
            enable_noise_suppression: true,
            enable_agc: true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_output_hides_the_password_of_an_ice_server() {
        let config = RealtimeAudioConfig {
            ice_servers: vec![RTCIceServer {
                urls: vec!["turn:turn.example.com".to_owned()],
                username: "caller".to_owned(),
                credential: "hidden".to_owned(),
            }],
            ..Default::default()
        };
        let text = format!("{config:?}");
        assert!(text.contains("turn:turn.example.com"), "{text}");
        assert!(
            !text.contains("hidden") && !text.contains("caller"),
            "{text}"
        );
    }
}
