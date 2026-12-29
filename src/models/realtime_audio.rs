//! # Local Audio Types for Realtime
//!
//! Audio buffers, voice activity results and connection statistics that stay on your
//! side of the connection. What goes over the wire is in
//! [`models::realtime`](crate::models::realtime).

#[path = "realtime_audio/session_config.rs"]
pub mod session_config;

#[path = "realtime_audio/audio_processing.rs"]
pub mod audio_processing;

pub use audio_processing::*;
pub use session_config::*;
