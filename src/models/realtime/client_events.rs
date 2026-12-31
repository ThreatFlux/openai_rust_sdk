//! Events sent to a Realtime session

use super::items::RealtimeItem;
use super::responses::RealtimeResponseParams;
use super::session::RealtimeSessionParams;
use crate::models::shapes::Unmodeled;
use crate::{De, Ser};
use base64::Engine as _;
use serde_json::Value;

/// An event for the server
///
/// To give an event an ID, send it with
/// [`send_with_id`](crate::api::websocket::EventConnection::send_with_id). The server
/// repeats the ID in an `error` event about it.
#[derive(Debug, Clone, PartialEq, Ser, De)]
#[serde(tag = "type")]
#[non_exhaustive]
pub enum RealtimeClientEvent {
    /// Change the session's configuration
    #[serde(rename = "session.update")]
    SessionUpdate {
        /// Fields to change
        session: RealtimeSessionParams,
    },
    /// Add audio to the input buffer
    #[serde(rename = "input_audio_buffer.append")]
    InputAudioBufferAppend {
        /// Base64 audio in the session's input format, at most 15 MiB
        audio: String,
    },
    /// Turn the input buffer into a user message. Not needed with turn detection.
    #[serde(rename = "input_audio_buffer.commit")]
    InputAudioBufferCommit,
    /// Empty the input buffer
    #[serde(rename = "input_audio_buffer.clear")]
    InputAudioBufferClear,
    /// Stop the audio that is playing. WebRTC and SIP only.
    #[serde(rename = "output_audio_buffer.clear")]
    OutputAudioBufferClear,
    /// Add an item to the conversation
    #[serde(rename = "conversation.item.create")]
    ConversationItemCreate {
        /// Item to insert after, or `root` for the beginning. Appends when left out.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        previous_item_id: Option<String>,
        /// The item
        item: Box<RealtimeItem>,
    },
    /// Ask for the server's copy of an item
    #[serde(rename = "conversation.item.retrieve")]
    ConversationItemRetrieve {
        /// ID of the item
        item_id: String,
    },
    /// Cut off the model's audio at the point the user has heard
    #[serde(rename = "conversation.item.truncate")]
    ConversationItemTruncate {
        /// ID of the model's message
        item_id: String,
        /// Index of the content part, `0`
        content_index: u32,
        /// Milliseconds of audio to keep
        audio_end_ms: u32,
    },
    /// Remove an item from the conversation
    #[serde(rename = "conversation.item.delete")]
    ConversationItemDelete {
        /// ID of the item
        item_id: String,
    },
    /// Let the model respond
    #[serde(rename = "response.create")]
    ResponseCreate {
        /// Settings of this response
        #[serde(default, skip_serializing_if = "Option::is_none")]
        response: Option<Box<RealtimeResponseParams>>,
    },
    /// Stop a running response
    #[serde(rename = "response.cancel")]
    ResponseCancel {
        /// Response to stop, by default the one in the conversation
        #[serde(default, skip_serializing_if = "Option::is_none")]
        response_id: Option<String>,
    },
    /// An event this SDK doesn't model, as JSON with its `type`
    #[serde(untagged)]
    Other(Unmodeled<Value>),
}

impl RealtimeClientEvent {
    /// Change the session's configuration
    pub fn update_session(session: impl Into<RealtimeSessionParams>) -> Self {
        Self::SessionUpdate {
            session: session.into(),
        }
    }

    /// Add raw audio bytes in the session's input format to the input buffer
    pub fn append_audio(audio: impl AsRef<[u8]>) -> Self {
        Self::InputAudioBufferAppend {
            audio: base64::engine::general_purpose::STANDARD.encode(audio),
        }
    }

    /// Append an item to the conversation
    #[must_use]
    pub fn create_item(item: RealtimeItem) -> Self {
        Self::ConversationItemCreate {
            previous_item_id: None,
            item: Box::new(item),
        }
    }

    /// Let the model respond with the session's settings
    #[must_use]
    pub const fn create_response() -> Self {
        Self::ResponseCreate { response: None }
    }

    /// Let the model respond with settings of its own
    #[must_use]
    pub fn create_response_with(params: RealtimeResponseParams) -> Self {
        Self::ResponseCreate {
            response: Some(Box::new(params)),
        }
    }
}
