//! # Realtime Models
//!
//! Types of the generally available Realtime API: session configuration, conversation
//! items, the events of a session, client secrets and calls, and translation sessions.
//!
//! Settings are built with `new` and `with_*`. A setting that isn't set isn't sent, and a
//! `without_*` method sends `null` where that turns something off. Values newer than this
//! SDK are kept: enums end in an `Other` or `Unknown` variant, and objects have an `extra` map.
//!
//! ```rust
//! use openai_rust_sdk::models::realtime::{
//!     RealtimeEagerness, RealtimeSemanticVad, RealtimeSessionConfig, RealtimeVoice,
//! };
//!
//! let config = RealtimeSessionConfig::new()
//!     .with_model("gpt-realtime-2.1")
//!     .with_instructions("You are a friendly concierge.")
//!     .with_voice(RealtimeVoice::Marin)
//!     .with_turn_detection(RealtimeSemanticVad::new().with_eagerness(RealtimeEagerness::Low));
//! assert_eq!(config.model.as_deref(), Some("gpt-realtime-2.1"));
//! ```

mod macros;

pub mod audio;
pub mod client_events;
pub mod items;
pub mod responses;
pub mod secrets;
pub mod server_events;
pub mod session;
pub mod tools;
pub mod translation;

pub use audio::*;
pub use client_events::*;
pub use items::*;
pub use responses::*;
pub use secrets::*;
pub use server_events::*;
pub use session::*;
pub use tools::*;
pub use translation::*;

#[cfg(test)]
mod tests;
