//! # Realtime over WebRTC
//!
//! [`RealtimeAudioApi`] opens Realtime sessions over WebRTC, with typed events on the
//! `oai-events` data channel and audio in both directions. The module also has local
//! helpers for voice activity detection and audio processing.
//!
//! The SDK includes G.711 but no Opus codec, so by default audio has telephone quality; see
//! [`RealtimeWebRtcCodec`]. On a server, the WebSocket of
//! [`RealtimeApi`](crate::api::realtime::RealtimeApi) with 24 kHz PCM is usually the better
//! choice.

#[path = "realtime_audio_impl/mod.rs"]
mod realtime_audio_impl;

pub use realtime_audio_impl::*;
