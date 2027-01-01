//! Events the application sends

use crate::Ser;
use crate::models::live::{LiveDecisionItem, LiveForkConfig, LiveSessionConfig, LiveSessionUpdate};
use crate::models::shapes::Unmodeled;
use serde_json::Value;

/// Context to add to a running session.
#[derive(Debug, Clone, Ser)]
#[non_exhaustive]
pub struct LiveContextAppend {
    /// Event ID.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub event_id: Option<String>,
    /// The delegation the text belongs to, or `None` for the whole session. The
    /// field is always sent.
    pub delegation_id: Option<String>,
    /// The text.
    pub content: String,
}

impl LiveContextAppend {
    /// Add context to the whole session.
    #[must_use]
    pub fn session(content: impl Into<String>) -> Self {
        Self {
            event_id: None,
            delegation_id: None,
            content: content.into(),
        }
    }

    /// Add context to one delegation.
    #[must_use]
    pub fn delegation(delegation_id: impl Into<String>, content: impl Into<String>) -> Self {
        Self {
            event_id: None,
            delegation_id: Some(delegation_id.into()),
            content: content.into(),
        }
    }

    /// Name the event, so that its answer can be told apart.
    #[must_use]
    pub fn with_event_id(mut self, event_id: impl Into<String>) -> Self {
        self.event_id = Some(event_id.into());
        self
    }
}

/// An event the application sends.
///
/// `event_id` is optional unless noted. The server repeats it as
/// `client_event_id` in the matching answer or error.
#[derive(Debug, Clone, Ser)]
#[serde(tag = "type")]
#[non_exhaustive]
pub enum LiveClientEvent {
    /// Starts a session on a new WebSocket. Wait for
    /// [`LiveServerEvent::SessionStarted`](crate::models::live::LiveServerEvent::SessionStarted) before sending anything else.
    #[serde(rename = "session.start")]
    SessionStart {
        /// Event ID.
        #[serde(skip_serializing_if = "Option::is_none")]
        event_id: Option<String>,
        /// Configuration of the session.
        session: Box<LiveSessionConfig>,
    },
    /// Starts a fork on a fork WebSocket.
    #[serde(rename = "session.start")]
    ForkStart {
        /// Event ID.
        #[serde(skip_serializing_if = "Option::is_none")]
        event_id: Option<String>,
        /// Overrides of the stored session. The default inherits everything.
        session: Box<LiveForkConfig>,
    },
    /// Changes delegation settings or triggers.
    #[serde(rename = "session.update")]
    SessionUpdate {
        /// Event ID.
        #[serde(skip_serializing_if = "Option::is_none")]
        event_id: Option<String>,
        /// The changes.
        session: Box<LiveSessionUpdate>,
    },
    /// Sends audio. Only on a primary WebSocket. The server does not confirm it.
    #[serde(rename = "session.input_audio.append")]
    InputAudioAppend {
        /// Event ID.
        #[serde(skip_serializing_if = "Option::is_none")]
        event_id: Option<String>,
        /// Base64 of raw audio in the session's format, without a container header.
        audio: String,
    },
    /// Stops listening to the audio input.
    #[serde(rename = "session.input_audio.mute")]
    InputAudioMute {
        /// Event ID.
        #[serde(skip_serializing_if = "Option::is_none")]
        event_id: Option<String>,
    },
    /// Listens to the audio input again.
    #[serde(rename = "session.input_audio.unmute")]
    InputAudioUnmute {
        /// Event ID.
        #[serde(skip_serializing_if = "Option::is_none")]
        event_id: Option<String>,
    },
    /// Plays a prepared recording. One can play at a time.
    #[serde(rename = "session.output_audio.fixture.play")]
    OutputAudioFixturePlay {
        /// Event ID.
        #[serde(skip_serializing_if = "Option::is_none")]
        event_id: Option<String>,
        /// Base64 of raw mono 16-bit little-endian PCM at 24 kHz, up to 30 seconds.
        audio: String,
    },
    /// Sends a keypad tone. Only on a sideband WebSocket of a phone call.
    #[serde(rename = "transport.dtmf.send")]
    DtmfSend {
        /// Event ID.
        #[serde(skip_serializing_if = "Option::is_none")]
        event_id: Option<String>,
        /// The key to send.
        event: String,
    },
    /// Adds developer instructions, up to 500 tokens.
    #[serde(rename = "session.instructions.append")]
    InstructionsAppend(LiveContextAppend),
    /// Adds silent context, such as progress of the delegated work.
    #[serde(rename = "session.thinking.append")]
    ThinkingAppend(LiveContextAppend),
    /// Adds context that the model should speak about.
    #[serde(rename = "session.commentary.append")]
    CommentaryAppend(LiveContextAppend),
    /// Evaluates the configured questions.
    #[serde(rename = "decision.create")]
    DecisionCreate {
        /// Event ID. Required, and never reused in the same session.
        event_id: String,
    },
    /// Adds an item for later decisions without evaluating the questions.
    #[serde(rename = "decision.item.create")]
    DecisionItemCreate {
        /// Event ID.
        #[serde(skip_serializing_if = "Option::is_none")]
        event_id: Option<String>,
        /// The item. Its ID is optional.
        item: LiveDecisionItem,
    },
    /// Removes an item from later decisions.
    #[serde(rename = "decision.item.delete")]
    DecisionItemDelete {
        /// Event ID.
        #[serde(skip_serializing_if = "Option::is_none")]
        event_id: Option<String>,
        /// The ID of the item.
        item_id: String,
    },
    /// Adds an item, such as a function result, to the Responses model behind the session.
    #[serde(rename = "response.item.create")]
    ResponseItemCreate {
        /// Event ID.
        #[serde(skip_serializing_if = "Option::is_none")]
        event_id: Option<String>,
        /// A Responses input item as JSON.
        item: Value,
    },
    /// Asks the Responses model behind the session for a response.
    #[serde(rename = "response.create")]
    ResponseCreate {
        /// Event ID.
        #[serde(skip_serializing_if = "Option::is_none")]
        event_id: Option<String>,
    },
    /// Ends the session. Keep reading until [`LiveServerEvent::SessionClosed`](crate::models::live::LiveServerEvent::SessionClosed).
    #[serde(rename = "session.close")]
    SessionClose {
        /// Event ID.
        #[serde(skip_serializing_if = "Option::is_none")]
        event_id: Option<String>,
    },
    /// An event this SDK doesn't model, sent as raw JSON.
    #[serde(untagged)]
    Raw(Unmodeled<Value>),
}

impl LiveClientEvent {
    /// Start a session on a new WebSocket.
    #[must_use]
    pub fn start(session: LiveSessionConfig) -> Self {
        Self::SessionStart {
            event_id: None,
            session: Box::new(session),
        }
    }

    /// Start a fork on a fork WebSocket.
    #[must_use]
    pub fn start_fork(overrides: LiveForkConfig) -> Self {
        Self::ForkStart {
            event_id: None,
            session: Box::new(overrides),
        }
    }

    /// Change delegation settings or triggers.
    #[must_use]
    pub fn update(session: LiveSessionUpdate) -> Self {
        Self::SessionUpdate {
            event_id: None,
            session: Box::new(session),
        }
    }

    /// End the session.
    #[must_use]
    pub const fn close() -> Self {
        Self::SessionClose { event_id: None }
    }

    /// Send raw audio bytes in the session's format.
    #[must_use]
    pub fn audio(bytes: &[u8]) -> Self {
        use base64::Engine as _;
        Self::InputAudioAppend {
            event_id: None,
            audio: base64::engine::general_purpose::STANDARD.encode(bytes),
        }
    }

    /// Return the result of a function that the Responses model called.
    #[must_use]
    pub fn function_output(call_id: impl Into<String>, output: impl Into<String>) -> Self {
        let (call_id, output): (String, String) = (call_id.into(), output.into());
        Self::ResponseItemCreate {
            event_id: None,
            item: serde_json::json!({
                "type": "function_call_output", "call_id": call_id, "output": output,
            }),
        }
    }
}
