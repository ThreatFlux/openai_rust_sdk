//! How the media of a session travels, and the replies to creating one

use crate::models::shapes::{Secret, Unmodeled, setters};
use crate::{De, Ser};
use serde_json::{Map, Value};

/// Credentials for SIP Digest authentication with your trunk provider.
#[derive(Debug, Clone, Ser, De)]
#[non_exhaustive]
pub struct LiveSipAuth {
    /// Provider username. Must contain a non-whitespace character, be at most 256 bytes, and
    /// contain no CR, LF, or NUL.
    pub username: String,
    /// Provider password. Must be at most 4096 bytes and contain no CR, LF, or NUL.
    pub password: Secret,
}

impl LiveSipAuth {
    /// Create it from the required fields.
    #[must_use]
    pub fn new(username: impl Into<String>, password: impl Into<Secret>) -> Self {
        Self {
            username: username.into(),
            password: password.into(),
        }
    }
}

/// How to sign in to the SIP trunk.
#[derive(Debug, Clone, Ser, De)]
#[serde(tag = "type", rename_all = "snake_case")]
#[non_exhaustive]
pub enum LiveSipTrunkAuth {
    /// SIP digest authentication.
    Digest(LiveSipAuth),
}

impl LiveSipTrunkAuth {
    /// Sign in with SIP digest authentication.
    #[must_use]
    pub fn digest(username: impl Into<String>, password: impl Into<Secret>) -> Self {
        Self::Digest(LiveSipAuth::new(username, password))
    }
}

/// SIP trunk configuration supplied for this call. Keep trunk credentials on your server. The
/// creation response does not return this configuration.
#[derive(Debug, Clone, Ser, De)]
#[non_exhaustive]
pub struct LiveSipTrunk {
    /// Provider endpoint in the form `sips:host[:port][;transport=tcp]`. The default port is 5061.
    /// IPv6 addresses must be bracketed. TLS signaling is required; plaintext SIP is not supported.
    /// Do not include userinfo, a path, URI headers, or other URI parameters. Local hostnames and
    /// literal private, loopback, link-local, unspecified, multicast, and broadcast IP addresses
    /// are rejected.
    pub provider_url: String,
    /// Credentials for SIP Digest authentication with your trunk provider.
    pub auth: LiveSipTrunkAuth,
    /// Caller phone number in E.164 format to use in the SIP From header.
    pub caller_number: String,
    /// Audio codec profiles to offer to the SIP provider, most preferred first. Names are
    /// case-insensitive and each profile may appear only once. Omit this field to offer all
    /// profiles in the order shown. - `opus` offers Opus as `opus/48000/2` (48 kHz RTP clock, 2
    /// channels). - `PCMU` offers G.711 μ-law as `PCMU/8000` (8 kHz RTP clock, 1 channel). - `PCMA`
    /// offers G.711 A-law as `PCMA/8000` (8 kHz RTP clock, 1 channel). - `AMR-WB` offers
    /// octet-aligned AMR-WB, mode 2 at 12.65 kbit/s as `AMR-WB/16000` (16 kHz RTP clock, 1
    /// channel). SDP format parameters are
    /// `max-red=0;mode-change-capability=2;mode-set=2;octet-align=1`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audio_codec_preferences: Option<Vec<String>>,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

impl LiveSipTrunk {
    /// Create it from the required fields.
    #[must_use]
    pub fn new(
        provider_url: impl Into<String>,
        auth: LiveSipTrunkAuth,
        caller_number: impl Into<String>,
    ) -> Self {
        Self {
            provider_url: provider_url.into(),
            auth,
            caller_number: caller_number.into(),
            audio_codec_preferences: None,
            extra: Unmodeled::default(),
        }
    }
}

setters! {
    LiveSipTrunk {
        with_audio_codec_preferences(audio_codec_preferences: Vec<String>);
    }
}

/// How the media of a new session travels.
#[derive(Debug, Clone, Ser, De)]
#[serde(tag = "type", rename_all = "snake_case")]
#[non_exhaustive]
pub enum LiveTransport {
    /// A WebRTC peer connection.
    Webrtc {
        /// The SDP offer of the browser or client.
        sdp: String,
    },
    /// An outbound phone call over the caller's own SIP trunk.
    Sip {
        /// The number to call, in E.164 format.
        destination: String,
        /// The trunk that places the call.
        trunk: LiveSipTrunk,
    },
}

impl LiveTransport {
    /// Connect over WebRTC with the SDP offer of the browser or client.
    #[must_use]
    pub fn webrtc(sdp_offer: impl Into<String>) -> Self {
        Self::Webrtc {
            sdp: sdp_offer.into(),
        }
    }

    /// Call a phone number, in E.164 format, over a SIP trunk.
    #[must_use]
    pub fn sip(destination: impl Into<String>, trunk: LiveSipTrunk) -> Self {
        Self::Sip {
            destination: destination.into(),
            trunk,
        }
    }
}

/// The transport part of a create or fork response.
#[derive(Debug, Clone, Ser, De)]
#[serde(tag = "type", rename_all = "snake_case")]
#[non_exhaustive]
pub enum LiveTransportAnswer {
    /// A WebRTC peer connection.
    Webrtc {
        /// The SDP answer to hand to the browser or client.
        sdp: String,
    },
    /// An outbound phone call. It may still be ringing.
    Sip,
    /// A transport this SDK doesn't model, kept as raw JSON.
    #[serde(untagged)]
    Other(Unmodeled<Value>),
}

/// The session part of a create or fork response.
#[derive(Debug, Clone, Ser, De)]
pub struct LiveSessionRef {
    /// The session ID, used to attach, control, fork and download the session.
    pub id: String,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

/// The answer to creating or forking a session.
#[derive(Debug, Clone, Ser, De)]
pub struct LiveSessionCreated {
    /// The new session.
    pub session: LiveSessionRef,
    /// The answer for the media connection.
    pub transport: LiveTransportAnswer,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}
