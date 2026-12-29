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
#[derive(Debug, Clone)]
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

    /// Audio buffer size in milliseconds (default: 20ms)
    pub buffer_size_ms: u32,

    /// Voice activity detection configuration
    pub vad_config: VoiceActivityDetectionConfig,

    /// How long connecting may take (default: 30 seconds)
    pub connection_timeout: Duration,

    /// Reconnection attempts. The SDK doesn't reconnect by itself, so this is for your own use.
    pub max_reconnect_attempts: u32,

    /// Enable automatic echo cancellation
    pub enable_aec: bool,

    /// Enable noise suppression
    pub enable_noise_suppression: bool,

    /// Enable automatic gain control
    pub enable_agc: bool,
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
