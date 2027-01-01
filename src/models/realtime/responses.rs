//! Responses of the model in a Realtime session

use super::audio::RealtimeAudio;
use super::items::RealtimeItem;
use super::session::{RealtimeMaxOutputTokens, RealtimePrompt, RealtimeReasoning};
use super::tools::{RealtimeModality, RealtimeTool, RealtimeToolChoice};
use crate::models::shapes::{Change, string_enum};
use crate::models::wire::{object, settings};
use serde_json::{Map, Value};
use std::collections::HashMap;

settings! {
    /// Settings of one response. What isn't set comes from the session.
    RealtimeResponseParams {
        /// Speech or text
        output_modalities: Vec<RealtimeModality> => with_output_modalities,
        /// Instructions in place of the session's
        instructions: String => with_instructions,
        /// Audio settings, of which only the format and voice of the output apply
        audio: RealtimeAudio => with_audio,
        /// Tools in place of the session's
        tools: Vec<RealtimeTool> => with_tools,
        /// How the model chooses tools
        tool_choice: RealtimeToolChoice => with_tool_choice,
        /// Whether the model may call several tools at once. Reasoning models only.
        parallel_tool_calls: bool => with_parallel_tool_calls,
        /// Reasoning settings
        reasoning: RealtimeReasoning => with_reasoning,
        /// Limit for the output tokens
        max_output_tokens: RealtimeMaxOutputTokens => with_max_output_tokens,
        /// `auto` adds the response to the conversation, `none` keeps it out
        conversation: String => with_conversation,
        /// Input in place of the conversation. An empty list means no context at all.
        input: Vec<RealtimeItem> => with_input,
        @nullable {
            /// Your own key-value pairs, which tell parallel responses apart
            metadata: HashMap<String, String> => with_metadata, without_metadata,
            /// Stored prompt template. OpenAI shut these down on 2026-11-30: send `instructions`.
            prompt: RealtimePrompt => with_prompt, without_prompt,
        }
    }
}

string_enum! {
    /// State of a response
    pub enum RealtimeResponseStatus {
        /// Still being generated
        InProgress = "in_progress",
        /// Finished
        Completed = "completed",
        /// Interrupted by the user or cancelled by the client
        Cancelled = "cancelled",
        /// Failed
        Failed = "failed",
        /// Cut off by a token limit or the content filter
        Incomplete = "incomplete",
    }
}

object! {
    /// Why a response failed
    RealtimeResponseError {
        @optional {
            /// Kind of error
            #[serde(rename = "type")]
            error_type: String,
            /// Error code
            code: String,
            /// Description
            message: String,
        }
    }
}

object! {
    /// Why a response ended the way it did
    RealtimeStatusDetails {
        @optional {
            /// Repeats the status
            #[serde(rename = "type")]
            status_type: String,
            /// `turn_detected`, `client_cancelled`, `max_output_tokens` or `content_filter`
            reason: String,
            /// Error of a failed response
            error: RealtimeResponseError,
        }
    }
}

object! {
    /// Input tokens that came from the cache, by kind
    RealtimeCachedTokens {
        @optional {
            /// Text tokens
            text_tokens: u64,
            /// Image tokens
            image_tokens: u64,
            /// Audio tokens
            audio_tokens: u64,
        }
    }
}

object! {
    /// Input tokens by kind
    RealtimeInputTokenDetails {
        @optional {
            /// Tokens that came from the cache
            cached_tokens: u64,
            /// Text tokens
            text_tokens: u64,
            /// Image tokens
            image_tokens: u64,
            /// Audio tokens
            audio_tokens: u64,
            /// Cached tokens by kind
            cached_tokens_details: RealtimeCachedTokens,
        }
    }
}

object! {
    /// Output tokens by kind
    RealtimeOutputTokenDetails {
        @optional {
            /// Text tokens
            text_tokens: u64,
            /// Audio tokens
            audio_tokens: u64,
        }
    }
}

object! {
    /// Tokens that a response is billed for
    RealtimeUsage {
        @optional {
            /// Input and output tokens
            total_tokens: u64,
            /// Input tokens, which include the conversation so far
            input_tokens: u64,
            /// Output tokens
            output_tokens: u64,
            /// Input tokens by kind
            input_token_details: RealtimeInputTokenDetails,
            /// Output tokens by kind
            output_token_details: RealtimeOutputTokenDetails,
        }
    }
}

object! {
    /// A response of the model
    RealtimeResponse {
        @optional {
            /// Response ID, such as `resp_1234`
            id: String,
            /// Object type, always `realtime.response`
            object: String,
            /// State
            status: RealtimeResponseStatus,
            /// Why the response ended this way
            status_details: RealtimeStatusDetails,
            /// Items generated so far, without raw audio
            output: Vec<RealtimeItem>,
            /// Your own key-value pairs
            metadata: HashMap<String, String>,
            /// Audio settings used
            audio: RealtimeAudio,
            /// Tokens billed
            usage: RealtimeUsage,
            /// Conversation the response belongs to
            conversation_id: String,
            /// Speech or text
            output_modalities: Vec<RealtimeModality>,
            /// Limit for the output tokens
            max_output_tokens: RealtimeMaxOutputTokens,
        }
    }
}

impl RealtimeResponse {
    /// Whether the response completed. Its audio can still be playing.
    #[must_use]
    pub fn is_completed(&self) -> bool {
        self.status == Some(RealtimeResponseStatus::Completed)
    }

    /// Why the response didn't complete, as one line of text. `None` if it did, is still
    /// running, or has no status.
    #[must_use]
    pub fn failure(&self) -> Option<String> {
        let status = self.status.as_ref()?;
        if matches!(
            status,
            RealtimeResponseStatus::Completed | RealtimeResponseStatus::InProgress
        ) {
            return None;
        }
        let mut text = status.as_str().to_string();
        if let Some(details) = &self.status_details {
            let error = details.error.as_ref();
            let parts = [
                details.reason.as_deref(),
                error.and_then(|error| error.code.as_deref()),
                error.and_then(|error| error.message.as_deref()),
            ];
            for part in parts.into_iter().flatten() {
                text.push_str(": ");
                text.push_str(part);
            }
        }
        Some(text)
    }
}
