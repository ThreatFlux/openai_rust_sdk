//! Events received from a Realtime session

use super::items::RealtimeItem;
use super::responses::RealtimeResponse;
use super::session::{RealtimeConversation, RealtimeSessionInfo};
use crate::error::{OpenAIError, Result};
use crate::models::typed_events::typed_events;
use crate::models::wire::object;
use base64::Engine as _;
use serde_json::{Map, Value};
use std::fmt;

object! {
    /// An error of the API. Most errors leave the session open.
    RealtimeError {
        /// Description. Empty if the server gives none, as it may for a failed transcription.
        #[serde(default, deserialize_with = "crate::models::wire::null_as_default")]
        message: String,
        @optional {
            /// Kind of error, such as `invalid_request_error`
            #[serde(rename = "type")]
            error_type: String,
            /// Error code
            code: String,
            /// Parameter the error is about
            param: String,
            /// ID of the client event that caused the error
            event_id: String,
        }
    }
}

impl fmt::Display for RealtimeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.message.is_empty() {
            f.write_str(self.error_type.as_deref().unwrap_or("unknown error"))?;
        } else {
            f.write_str(&self.message)?;
        }
        if let Some(code) = &self.code {
            write!(f, " ({code})")?;
        }
        Ok(())
    }
}

impl From<RealtimeError> for OpenAIError {
    fn from(error: RealtimeError) -> Self {
        Self::streaming(error.to_string())
    }
}

object! {
    /// An error
    RealtimeErrorEvent {
        /// The error
        error: RealtimeError,
        @optional {
            /// Event ID
            event_id: String,
        }
    }
}

object! {
    /// A session was created or changed
    RealtimeSessionEvent {
        /// The session with its effective configuration
        session: RealtimeSessionInfo,
        @optional {
            /// Event ID
            event_id: String,
        }
    }
}

object! {
    /// A conversation was created
    RealtimeConversationEvent {
        /// The conversation
        conversation: RealtimeConversation,
        @optional {
            /// Event ID
            event_id: String,
        }
    }
}

object! {
    /// An event about an item, with its content
    RealtimeItemEvent {
        /// The item
        item: RealtimeItem,
        @optional {
            /// Event ID
            event_id: String,
            /// Item before this one
            previous_item_id: String,
        }
    }
}

object! {
    /// An event about an item, by its ID
    RealtimeItemIdEvent {
        /// ID of the item
        item_id: String,
        @optional {
            /// Event ID
            event_id: String,
            /// Item before this one, when the event is about a new item
            previous_item_id: String,
        }
    }
}

object! {
    /// An item was truncated
    RealtimeTruncatedEvent {
        /// ID of the item
        item_id: String,
        /// Index of the content part
        content_index: u32,
        /// Milliseconds of audio kept
        audio_end_ms: u64,
        @optional {
            /// Event ID
            event_id: String,
        }
    }
}

object! {
    /// An event without further data
    RealtimeSimpleEvent {
        @optional {
            /// Event ID
            event_id: String,
        }
    }
}

object! {
    /// Turn detection heard speech start or stop, or ran into its idle timeout
    RealtimeSpeechEvent {
        /// ID of the user message that the audio becomes
        item_id: String,
        @optional {
            /// Event ID
            event_id: String,
            /// Start, in milliseconds of audio since the session began
            audio_start_ms: u64,
            /// End, in milliseconds of audio since the session began
            audio_end_ms: u64,
        }
    }
}

object! {
    /// The caller pressed a telephone key
    RealtimeDtmfEvent {
        /// The key: `0` to `9`, `*`, `#` or `A` to `D`
        event: String,
        @optional {
            /// Event ID
            event_id: String,
            /// Unix time at which the server received it
            received_at: i64,
        }
    }
}

object! {
    /// Log probability of a transcribed token
    RealtimeLogProb {
        /// The token
        token: String,
        /// Its log probability
        logprob: f64,
        @optional {
            /// The token's UTF-8 bytes
            bytes: Vec<u8>,
        }
    }
}

object! {
    /// The transcript of an item grew
    RealtimeTranscriptionDelta {
        /// ID of the user message
        item_id: String,
        @optional {
            /// Event ID
            event_id: String,
            /// Index of the content part
            content_index: u32,
            /// New text
            delta: String,
            /// Log probabilities, if the session includes them
            logprobs: Vec<RealtimeLogProb>,
        }
    }
}

object! {
    /// A language heard in the audio
    RealtimeTranscriptionLanguage {
        /// Language code
        code: String,
    }
}

object! {
    /// The transcript of an item is complete
    RealtimeTranscriptionCompleted {
        /// ID of the user message
        item_id: String,
        /// The transcript
        transcript: String,
        @optional {
            /// Event ID
            event_id: String,
            /// Index of the content part
            content_index: u32,
            /// Languages heard
            languages: Vec<RealtimeTranscriptionLanguage>,
            /// Log probabilities, if the session includes them
            logprobs: Vec<RealtimeLogProb>,
            /// What the transcription is billed for, by tokens or by seconds
            usage: Value,
        }
    }
}

object! {
    /// The transcription of an item failed
    RealtimeTranscriptionFailed {
        /// ID of the user message
        item_id: String,
        /// The error
        error: RealtimeError,
        @optional {
            /// Event ID
            event_id: String,
            /// Index of the content part
            content_index: u32,
        }
    }
}

object! {
    /// A part of a transcript with its speaker
    RealtimeTranscriptionSegment {
        /// ID of the user message
        item_id: String,
        /// Text of the segment
        text: String,
        /// ID of the segment
        id: String,
        /// Speaker label
        speaker: String,
        /// Start in seconds
        start: f64,
        /// End in seconds
        end: f64,
        @optional {
            /// Event ID
            event_id: String,
            /// Index of the content part
            content_index: u32,
        }
    }
}

object! {
    /// The server started, finished or cleared its output audio. WebRTC and SIP only.
    RealtimeOutputBufferEvent {
        @optional {
            /// Event ID
            event_id: String,
            /// Response the audio belongs to
            response_id: String,
        }
    }
}

object! {
    /// A response started or ended
    RealtimeResponseEvent {
        /// The response
        response: RealtimeResponse,
        @optional {
            /// Event ID
            event_id: String,
        }
    }
}

object! {
    /// An item of a response started or ended
    RealtimeOutputItemEvent {
        /// ID of the response
        response_id: String,
        /// Index of the item in the response
        output_index: u32,
        /// The item
        item: RealtimeItem,
        @optional {
            /// Event ID
            event_id: String,
        }
    }
}

object! {
    /// A part of the model's message
    RealtimeContentPart {
        @optional {
            /// `audio` or `text`
            #[serde(rename = "type")]
            part_type: String,
            /// Text of a text part
            text: String,
            /// Base64 audio of an audio part
            audio: String,
            /// Transcript of an audio part
            transcript: String,
        }
    }
}

object! {
    /// A content part started or ended
    RealtimeContentPartEvent {
        /// ID of the response
        response_id: String,
        /// ID of the item
        item_id: String,
        /// Index of the item in the response
        output_index: u32,
        /// Index of the part in the item
        content_index: u32,
        /// The part
        part: RealtimeContentPart,
        @optional {
            /// Event ID
            event_id: String,
        }
    }
}

object! {
    /// A piece of the model's text, transcript or audio
    RealtimeDelta {
        /// ID of the response
        response_id: String,
        /// ID of the item
        item_id: String,
        /// Index of the item in the response
        output_index: u32,
        /// Index of the part in the item
        content_index: u32,
        /// New text, or base64 audio
        delta: String,
        @optional {
            /// Event ID
            event_id: String,
        }
    }
}

impl RealtimeDelta {
    /// Decode the audio of a `response.output_audio.delta` event
    ///
    /// # Errors
    ///
    /// Returns an error if `delta` isn't base64.
    pub fn audio(&self) -> Result<Vec<u8>> {
        decode_audio(&self.delta)
    }
}

/// Decode base64 audio
pub(super) fn decode_audio(audio: &str) -> Result<Vec<u8>> {
    base64::engine::general_purpose::STANDARD
        .decode(audio)
        .map_err(crate::parse_err!("Invalid audio in an event: {}"))
}

object! {
    /// The model's text, transcript or audio is complete
    RealtimeOutputDone {
        /// ID of the response
        response_id: String,
        /// ID of the item
        item_id: String,
        /// Index of the item in the response
        output_index: u32,
        /// Index of the part in the item
        content_index: u32,
        @optional {
            /// Event ID
            event_id: String,
            /// Complete text, for `response.output_text.done`
            text: String,
            /// Complete transcript, for `response.output_audio_transcript.done`
            transcript: String,
        }
    }
}

object! {
    /// The arguments of a function or MCP call grew
    RealtimeArgumentsDelta {
        /// ID of the response
        response_id: String,
        /// ID of the item
        item_id: String,
        /// Index of the item in the response
        output_index: u32,
        /// New part of the JSON text
        delta: String,
        @optional {
            /// Event ID
            event_id: String,
            /// ID to answer the call with. Function calls only.
            call_id: String,
        }
    }
}

object! {
    /// The arguments of a function or MCP call are complete
    RealtimeArgumentsDone {
        /// ID of the response
        response_id: String,
        /// ID of the item
        item_id: String,
        /// Index of the item in the response
        output_index: u32,
        /// Arguments as JSON text
        arguments: String,
        @optional {
            /// Event ID
            event_id: String,
            /// ID to answer the call with. Function calls only.
            call_id: String,
            /// Name of the function. Function calls only.
            name: String,
        }
    }
}

object! {
    /// An MCP call changed its state
    RealtimeMcpCallEvent {
        /// ID of the item
        item_id: String,
        /// Index of the item in the response
        output_index: u32,
        @optional {
            /// Event ID
            event_id: String,
        }
    }
}

object! {
    /// A rate limit after the reservation for the current response
    RealtimeRateLimit {
        @optional {
            /// `requests` or `tokens`
            name: String,
            /// Most that is allowed
            limit: u64,
            /// What is left
            remaining: u64,
            /// Seconds until the limit resets
            reset_seconds: f64,
        }
    }
}

object! {
    /// Current rate limits
    RealtimeRateLimitsEvent {
        /// The limits
        rate_limits: Vec<RealtimeRateLimit>,
        @optional {
            /// Event ID
            event_id: String,
        }
    }
}

typed_events! {
    /// An event of the server
    ///
    /// Event types without a variant arrive as `Unknown` with their complete JSON, and
    /// fields without a name of their own in the payload's `extra`.
    RealtimeServerEvent {
        /// Something went wrong. The session usually stays open.
        Error(RealtimeErrorEvent) = "error",
        /// The session is open. This is the first event of a connection.
        SessionCreated(RealtimeSessionEvent) = "session.created",
        /// The configuration changed
        SessionUpdated(RealtimeSessionEvent) = "session.updated",
        /// The conversation was created
        ConversationCreated(RealtimeConversationEvent) = "conversation.created",
        /// An item was created
        ConversationItemCreated(RealtimeItemEvent) = "conversation.item.created",
        /// An item was added to the conversation
        ConversationItemAdded(RealtimeItemEvent) = "conversation.item.added",
        /// An item is final
        ConversationItemDone(RealtimeItemEvent) = "conversation.item.done",
        /// Answer to `conversation.item.retrieve`
        ConversationItemRetrieved(RealtimeItemEvent) = "conversation.item.retrieved",
        /// An item was truncated
        ConversationItemTruncated(RealtimeTruncatedEvent) = "conversation.item.truncated",
        /// An item was deleted
        ConversationItemDeleted(RealtimeItemIdEvent) = "conversation.item.deleted",
        /// The transcript of the user's audio grew
        InputAudioTranscriptionDelta(RealtimeTranscriptionDelta) =
            "conversation.item.input_audio_transcription.delta",
        /// A segment of the user's audio was transcribed
        InputAudioTranscriptionSegment(RealtimeTranscriptionSegment) =
            "conversation.item.input_audio_transcription.segment",
        /// The transcript of the user's audio is complete
        InputAudioTranscriptionCompleted(RealtimeTranscriptionCompleted) =
            "conversation.item.input_audio_transcription.completed",
        /// The user's audio could not be transcribed
        InputAudioTranscriptionFailed(RealtimeTranscriptionFailed) =
            "conversation.item.input_audio_transcription.failed",
        /// The input buffer became a user message
        InputAudioBufferCommitted(RealtimeItemIdEvent) = "input_audio_buffer.committed",
        /// The input buffer was cleared
        InputAudioBufferCleared(RealtimeSimpleEvent) = "input_audio_buffer.cleared",
        /// The user started to speak. Stop playing the model's audio.
        InputAudioBufferSpeechStarted(RealtimeSpeechEvent) = "input_audio_buffer.speech_started",
        /// The user stopped speaking
        InputAudioBufferSpeechStopped(RealtimeSpeechEvent) = "input_audio_buffer.speech_stopped",
        /// The user has been silent for `idle_timeout_ms`
        InputAudioBufferTimeoutTriggered(RealtimeSpeechEvent) =
            "input_audio_buffer.timeout_triggered",
        /// The caller pressed a telephone key. SIP only.
        InputAudioBufferDtmfEventReceived(RealtimeDtmfEvent) =
            "input_audio_buffer.dtmf_event_received",
        /// The server started to send audio. WebRTC and SIP only.
        OutputAudioBufferStarted(RealtimeOutputBufferEvent) = "output_audio_buffer.started",
        /// All audio was sent. WebRTC and SIP only.
        OutputAudioBufferStopped(RealtimeOutputBufferEvent) = "output_audio_buffer.stopped",
        /// The audio was cut off. WebRTC and SIP only.
        OutputAudioBufferCleared(RealtimeOutputBufferEvent) = "output_audio_buffer.cleared",
        /// A response started
        ResponseCreated(RealtimeResponseEvent) = "response.created",
        /// A response ended. Check its status.
        ResponseDone(RealtimeResponseEvent) = "response.done",
        /// An item of a response started
        ResponseOutputItemAdded(RealtimeOutputItemEvent) = "response.output_item.added",
        /// An item of a response ended
        ResponseOutputItemDone(RealtimeOutputItemEvent) = "response.output_item.done",
        /// A content part started
        ResponseContentPartAdded(RealtimeContentPartEvent) = "response.content_part.added",
        /// A content part ended
        ResponseContentPartDone(RealtimeContentPartEvent) = "response.content_part.done",
        /// New text
        ResponseOutputTextDelta(RealtimeDelta) = "response.output_text.delta",
        /// The text is complete
        ResponseOutputTextDone(RealtimeOutputDone) = "response.output_text.done",
        /// New words of the transcript of the model's speech
        ResponseOutputAudioTranscriptDelta(RealtimeDelta) =
            "response.output_audio_transcript.delta",
        /// The transcript of the model's speech is complete
        ResponseOutputAudioTranscriptDone(RealtimeOutputDone) =
            "response.output_audio_transcript.done",
        /// New audio. [`RealtimeDelta::audio`] decodes it.
        ResponseOutputAudioDelta(RealtimeDelta) = "response.output_audio.delta",
        /// The audio is complete
        ResponseOutputAudioDone(RealtimeOutputDone) = "response.output_audio.done",
        /// New part of a function call's arguments
        ResponseFunctionCallArgumentsDelta(RealtimeArgumentsDelta) =
            "response.function_call_arguments.delta",
        /// The arguments of a function call are complete
        ResponseFunctionCallArgumentsDone(RealtimeArgumentsDone) =
            "response.function_call_arguments.done",
        /// New part of an MCP call's arguments
        ResponseMcpCallArgumentsDelta(RealtimeArgumentsDelta) =
            "response.mcp_call_arguments.delta",
        /// The arguments of an MCP call are complete
        ResponseMcpCallArgumentsDone(RealtimeArgumentsDone) = "response.mcp_call_arguments.done",
        /// An MCP call is running
        ResponseMcpCallInProgress(RealtimeMcpCallEvent) = "response.mcp_call.in_progress",
        /// An MCP call succeeded
        ResponseMcpCallCompleted(RealtimeMcpCallEvent) = "response.mcp_call.completed",
        /// An MCP call failed
        ResponseMcpCallFailed(RealtimeMcpCallEvent) = "response.mcp_call.failed",
        /// The tools of an MCP server are being listed
        McpListToolsInProgress(RealtimeItemIdEvent) = "mcp_list_tools.in_progress",
        /// The tools of an MCP server were listed
        McpListToolsCompleted(RealtimeItemIdEvent) = "mcp_list_tools.completed",
        /// The tools of an MCP server could not be listed
        McpListToolsFailed(RealtimeItemIdEvent) = "mcp_list_tools.failed",
        /// Current rate limits, sent when a response starts
        RateLimitsUpdated(RealtimeRateLimitsEvent) = "rate_limits.updated",
    }
}
