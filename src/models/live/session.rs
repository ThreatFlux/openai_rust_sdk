//! Session settings, and the session as the server reports it

use crate::models::live::{LiveDecisionTrigger, LiveDelegation, LiveDelegationUpdate};
use crate::models::shapes::{Unmodeled, setters, string_enum};
use crate::{De, Ser};
use serde_json::{Map, Value};

/// Raw audio format of a WebSocket session, used in both directions.
#[derive(Debug, Clone, Ser, De)]
#[serde(tag = "type")]
#[non_exhaustive]
pub enum LiveAudioFormat {
    /// Raw, mono 16-bit little-endian PCM audio for a Live WebSocket connection.
    #[serde(rename = "audio/pcm")]
    Pcm {
        /// Samples per second: 16000 or 24000.
        rate: u32,
    },
    /// Raw, mono G.711 μ-law audio for a Live WebSocket connection.
    #[serde(rename = "audio/pcmu")]
    Pcmu {
        /// Samples per second, always 8000.
        rate: u32,
    },
    /// Raw, mono G.711 A-law audio for a Live WebSocket connection.
    #[serde(rename = "audio/pcma")]
    Pcma {
        /// Samples per second, always 8000.
        rate: u32,
    },
    /// A value this SDK doesn't model, kept as raw JSON. A known type whose
    /// fields do not match the documented shape also lands here.
    #[serde(untagged)]
    Other(Unmodeled<Value>),
}

/// The voice of a session: a built-in voice by name, or a custom voice by ID.
#[derive(Debug, Clone, Ser, De)]
#[serde(untagged)]
#[non_exhaustive]
pub enum LiveVoice {
    /// A built-in voice, such as `marin`.
    BuiltIn(String),
    /// A custom voice.
    Custom {
        /// The ID of the custom voice.
        id: String,
    },
}

impl From<&str> for LiveVoice {
    fn from(value: &str) -> Self {
        Self::BuiltIn(value.to_string())
    }
}

/// How the session sounds.
#[derive(Debug, Clone, Default, Ser, De)]
#[non_exhaustive]
pub struct LiveAudioOutput {
    /// The voice of the session. It cannot change once the session has started.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub voice: Option<LiveVoice>,
    /// Gain applied to the mixed output before recording and encoding, from -12 to +12 dB. Defaults
    /// to 0 dB (unchanged). Negative values lower the volume. Positive values raise it, subject to
    /// peak limiting. Cannot change after startup.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gain_db: Option<f64>,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

impl LiveAudioOutput {
    /// Start empty; every field is optional.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

setters! {
    LiveAudioOutput {
        with_voice(voice: into LiveVoice);
        with_gain_db(gain_db: f64);
    }
}

/// Audio settings of a session.
#[derive(Debug, Clone, Default, Ser, De)]
#[non_exhaustive]
pub struct LiveAudio {
    /// Choose the voice and output gain before starting the Live session.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output: Option<LiveAudioOutput>,
    /// Raw audio format. Only for WebSocket sessions; WebRTC and SIP negotiate it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub format: Option<LiveAudioFormat>,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

impl LiveAudio {
    /// Start empty; every field is optional.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

setters! {
    LiveAudio {
        with_output(output: LiveAudioOutput);
        with_format(format: LiveAudioFormat);
    }
}

string_enum! {
    /// Who wrote a start-up message.
    pub enum LiveMessageRole {
        /// The application developer.
        Developer = "developer",
        /// The end user.
        User = "user",
        /// The model.
        Assistant = "assistant",
    }
}

/// The text of a start-up message.
#[derive(Debug, Clone, Ser, De)]
#[serde(tag = "type", rename_all = "snake_case")]
#[non_exhaustive]
pub enum LiveInitialText {
    /// Text of a developer or user message.
    InputText {
        /// The text.
        text: String,
    },
    /// Text of an assistant message.
    OutputText {
        /// The text.
        text: String,
    },
    /// Text of an assistant message, in the older spelling.
    Text {
        /// The text.
        text: String,
    },
}

/// A message the conversation starts with.
#[derive(Debug, Clone, Ser, De)]
#[serde(tag = "type")]
#[non_exhaustive]
pub enum LiveInitialItem {
    /// A message.
    #[serde(rename = "message")]
    Message {
        /// Who wrote it.
        role: LiveMessageRole,
        /// What it says.
        content: Vec<LiveInitialText>,
        /// Item ID.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        id: Option<String>,
        /// `completed` or `incomplete`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        status: Option<String>,
    },
    /// An item this SDK doesn't model, kept as raw JSON.
    #[serde(untagged)]
    Other(Unmodeled<Value>),
}

impl LiveInitialItem {
    /// Create a developer message.
    #[must_use]
    pub fn developer(text: impl Into<String>) -> Self {
        Self::message(
            LiveMessageRole::Developer,
            LiveInitialText::InputText { text: text.into() },
        )
    }

    /// Create a user message.
    #[must_use]
    pub fn user(text: impl Into<String>) -> Self {
        Self::message(
            LiveMessageRole::User,
            LiveInitialText::InputText { text: text.into() },
        )
    }

    /// Create an assistant message.
    #[must_use]
    pub fn assistant(text: impl Into<String>) -> Self {
        Self::message(
            LiveMessageRole::Assistant,
            LiveInitialText::OutputText { text: text.into() },
        )
    }

    /// Create a message with one text part.
    fn message(role: LiveMessageRole, text: LiveInitialText) -> Self {
        Self::Message {
            role,
            content: vec![text],
            id: None,
            status: None,
        }
    }
}

string_enum! {
    /// How readily the model starts speaking during a pause.
    pub enum LiveSpeechEagerness {
        /// `low`.
        Low = "low",
        /// `medium`.
        Medium = "medium",
        /// `high`.
        High = "high",
    }
}

/// Which events a browser may send or receive.
#[derive(Debug, Clone, Ser, De)]
#[serde(untagged)]
#[non_exhaustive]
pub enum LiveEventFilter<T> {
    /// The events in the list. An empty list allows none.
    Only(Vec<T>),
    /// The word `all`, which allows every event.
    Keyword(String),
}

impl<T> LiveEventFilter<T> {
    /// Allow every event.
    #[must_use]
    pub fn all() -> Self {
        Self::Keyword("all".to_string())
    }
}

/// A Live server event selector for the WebRTC frontend data channel.
#[derive(Debug, Clone, Ser, De)]
#[non_exhaustive]
pub struct LiveAllowedServerEvent {
    /// The outer Live server event type. Use `response.event` for Responses events.
    #[serde(rename = "type")]
    pub kind: String,
    /// The nested Responses event type. Required when type is `response.event`; forbidden for other
    /// event types.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub response_event: Option<String>,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

impl LiveAllowedServerEvent {
    /// Create it from the required fields.
    #[must_use]
    pub fn new(kind: impl Into<String>) -> Self {
        Self {
            kind: kind.into(),
            response_event: None,
            extra: Unmodeled::default(),
        }
    }
}

setters! {
    LiveAllowedServerEvent {
        with_response_event(response_event: into String);
    }
}

/// Control which Live events an untrusted WebRTC frontend can send and receive over its data
/// channel. These restrictions do not apply to trusted sideband connections.
#[derive(Debug, Clone, Default, Ser, De)]
#[non_exhaustive]
pub struct LiveDataChannelConfig {
    /// Client event types that the frontend data channel may send. Use `all` to allow every client
    /// event; an empty array allows none. Omission preserves the existing allow-all behavior.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub allowed_client_events: Option<LiveEventFilter<String>>,
    /// Server events that may be sent to the frontend data channel. Use `all` to allow every server
    /// event; an empty array allows none. Omission preserves the existing allow-all behavior.
    /// Responses events use an object with type `response.event` and a response_event selector.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub allowed_server_events: Option<LiveEventFilter<LiveAllowedServerEvent>>,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

impl LiveDataChannelConfig {
    /// Start empty; every field is optional.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

setters! {
    LiveDataChannelConfig {
        with_allowed_client_events(allowed_client_events: LiveEventFilter<String>);
        with_allowed_server_events(allowed_server_events: LiveEventFilter<LiveAllowedServerEvent>);
    }
}

/// Startup-only capabilities for an untrusted frontend attached to a unified WebRTC session.
/// Trusted sideband connections are unaffected.
#[derive(Debug, Clone, Ser, De)]
#[non_exhaustive]
pub struct LiveClientConfig {
    /// Client and server event permissions for the WebRTC frontend data channel.
    pub data_channel: LiveDataChannelConfig,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

impl LiveClientConfig {
    /// Create it from the required fields.
    #[must_use]
    pub fn new(data_channel: LiveDataChannelConfig) -> Self {
        Self {
            data_channel,
            extra: Unmodeled::default(),
        }
    }
}

/// What wakes a session on standby.
#[derive(Debug, Clone, Ser, De)]
#[serde(tag = "type", rename_all = "snake_case")]
#[non_exhaustive]
pub enum LiveWakePolicy {
    /// Speech on the microphone.
    Speech {
        /// How strong the evidence of speech has to be, from 0 to 1. OpenAI uses
        /// 0.5 when it is missing.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        vad_threshold: Option<f64>,
    },
}

/// Configuration of a new session. The same type serves WebRTC, SIP and WebSocket sessions; the
/// field notes say where a setting applies.
#[derive(Debug, Clone, Ser, De)]
#[non_exhaustive]
pub struct LiveSessionConfig {
    /// The Live model to use for the accepted call.
    pub model: String,
    /// A stable identifier for your end user, used for safety monitoring and abuse detection.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub safety_identifier: Option<String>,
    /// Frontend instructions for voice, conversation, interruptions, and when to delegate. Start
    /// with the [Live prompting
    /// guide](https://developers.openai.com/api/docs/guides/live-prompting); put business rules and
    /// tool workflows in a separate [backend
    /// prompt](https://developers.openai.com/api/docs/guides/live-delegation#start-with-your-existing-backend-prompt).
    /// Limited to 16,384 client-supplied tokens. Omitted or blank instructions use server defaults.
    /// Immutable after startup.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instructions: Option<String>,
    /// How readily the model starts speaking during a pause. Defaults to `medium`. With `low`, the
    /// model gives the caller more time to continue speaking. With `high`, the model may reply
    /// sooner or interrupt a caller who pauses to think. Immutable after startup.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speech_eagerness: Option<LiveSpeechEagerness>,
    /// Startup audio configuration. WebRTC and SIP negotiate their audio format on the media
    /// transport.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audio: Option<LiveAudio>,
    /// Who does the work that the Live model hands off. Its type cannot change later.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delegation: Option<LiveDelegation>,
    /// At most one Decisions trigger per transcript event type. Triggers run independently of
    /// delegation. On update, omit triggers to keep the current configuration, send a list to
    /// replace it, or send an empty list to disable triggers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub triggers: Option<Vec<LiveDecisionTrigger>>,
    /// Whether to store the session for later forking and recording download. Defaults to false for
    /// new sessions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub store: Option<bool>,
    /// Ordered text-only history supplied before startup. Supports developer, user, and assistant
    /// messages with one text part each; at most 128 messages and a configured rendered-token limit
    /// (8,192 by default).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input: Option<Vec<LiveInitialItem>>,
    /// Limits on what the browser may send and receive. Only for WebRTC sessions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub client: Option<LiveClientConfig>,
    /// Keeps the session on standby until speech is heard. Only for WebRTC sessions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wake_policy: Option<LiveWakePolicy>,
    /// Seconds without speech before the session goes on standby. Only for WebRTC sessions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub idle_timeout_s: Option<u64>,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

impl LiveSessionConfig {
    /// Create it from the required fields.
    #[must_use]
    pub fn new(model: impl Into<String>) -> Self {
        Self {
            model: model.into(),
            safety_identifier: None,
            instructions: None,
            speech_eagerness: None,
            audio: None,
            delegation: None,
            triggers: None,
            store: None,
            input: None,
            client: None,
            wake_policy: None,
            idle_timeout_s: None,
            extra: Unmodeled::default(),
        }
    }
}

setters! {
    LiveSessionConfig {
        with_safety_identifier(safety_identifier: into String);
        with_instructions(instructions: into String);
        with_speech_eagerness(speech_eagerness: LiveSpeechEagerness);
        with_audio(audio: LiveAudio);
        with_delegation(delegation: LiveDelegation);
        with_triggers(triggers: Vec<LiveDecisionTrigger>);
        with_store(store: bool);
        with_input(input: Vec<LiveInitialItem>);
        with_client(client: LiveClientConfig);
        with_wake_policy(wake_policy: LiveWakePolicy);
        with_idle_timeout_s(idle_timeout_s: u64);
    }
}

/// Overrides for a fork. Everything left out comes from the stored session.
#[derive(Debug, Clone, Default, Ser, De)]
#[non_exhaustive]
pub struct LiveForkConfig {
    /// Whether to store the forked session. Omission inherits the stored session's setting.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub store: Option<bool>,
    /// Changes to the Responses delegation of the stored session.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delegation: Option<LiveDelegationUpdate>,
    /// Limits on what the browser may send and receive. Only for WebRTC forks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub client: Option<LiveClientConfig>,
    /// Audio settings. Only for WebSocket forks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audio: Option<LiveAudio>,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

impl LiveForkConfig {
    /// Start empty; every field is optional.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

setters! {
    LiveForkConfig {
        with_store(store: bool);
        with_delegation(delegation: LiveDelegationUpdate);
        with_client(client: LiveClientConfig);
        with_audio(audio: LiveAudio);
    }
}

/// Changes to an active Live session's delegation settings and transcript triggers.
#[derive(Debug, Clone, Default, Ser, De)]
#[non_exhaustive]
pub struct LiveSessionUpdate {
    /// Delegation settings to change. The type has to match the session.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delegation: Option<LiveDelegationUpdate>,
    /// At most one Decisions trigger per transcript event type. Triggers run independently of
    /// delegation. On update, omit triggers to keep the current configuration, send a list to
    /// replace it, or send an empty list to disable triggers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub triggers: Option<Vec<LiveDecisionTrigger>>,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

impl LiveSessionUpdate {
    /// Start empty; every field is optional.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

setters! {
    LiveSessionUpdate {
        with_delegation(delegation: LiveDelegationUpdate);
        with_triggers(triggers: Vec<LiveDecisionTrigger>);
    }
}

/// A running session, as the server reports it.
#[derive(Debug, Clone, Ser, De)]
pub struct LiveSession {
    /// The model to use.
    pub model: String,
    /// A stable identifier for your end user, used for safety monitoring and abuse detection.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub safety_identifier: Option<String>,
    /// Frontend instructions for voice, conversation, interruptions, and when to delegate. Start
    /// with the [Live prompting
    /// guide](https://developers.openai.com/api/docs/guides/live-prompting); put business rules and
    /// tool workflows in a separate [backend
    /// prompt](https://developers.openai.com/api/docs/guides/live-delegation#start-with-your-existing-backend-prompt).
    /// Limited to 16,384 client-supplied tokens. Omitted or blank instructions use server defaults.
    /// Immutable after startup.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instructions: Option<String>,
    /// The speech eagerness resolved at session startup.
    pub speech_eagerness: LiveSpeechEagerness,
    /// Ordered text-only history supplied before startup. Supports developer, user, and assistant
    /// messages with one text part each; at most 128 messages and a configured rendered-token limit
    /// (8,192 by default).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input: Option<Vec<LiveInitialItem>>,
    /// Startup audio configuration. Only primary WebSockets accept audio.format; WebRTC and SIP
    /// negotiate their media format. Voice, gain, and format are immutable after startup.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audio: Option<LiveAudio>,
    /// Who does the work that the Live model hands off.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delegation: Option<LiveDelegation>,
    /// At most one Decisions trigger per transcript event type. Triggers run independently of
    /// delegation. On update, omit triggers to keep the current configuration, send a list to
    /// replace it, or send an empty list to disable triggers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub triggers: Option<Vec<LiveDecisionTrigger>>,
    /// Whether to store the session for later forking and recording download. Defaults to false for
    /// new sessions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub store: Option<bool>,
    /// Startup-only capabilities for an untrusted frontend attached to a unified WebRTC session.
    /// Trusted sideband connections are unaffected.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub client: Option<LiveClientConfig>,
    /// The unique ID of the Live session. Use this ID for sideband connections, forking, and
    /// recording download.
    pub id: String,
    /// Unix time in seconds when the session ends.
    pub expires_at: i64,
    /// The status of the session snapshot. Always `active`, including the final snapshot in
    /// session.closed; use the event type to determine that the session has closed.
    pub status: String,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}
