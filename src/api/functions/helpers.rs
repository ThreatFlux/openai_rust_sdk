use crate::models::functions::FunctionCall;
use crate::models::responses::response_types::ended_early;
use crate::models::responses_v2::{assistant_messages, is_cut_off};
use serde_json::Value;

use super::client::{FunctionCallEvent, FunctionsApi};

/// Result of a function calling response
#[derive(Debug, Clone)]
pub struct FunctionResponseResult {
    /// Text content from the response
    pub content: Option<String>,
    /// Why the model declined to answer. There is no `content` then.
    pub refusal: Option<String>,
    /// Calls of functions and custom tools. The arguments of a custom tool are its raw input text.
    ///
    /// If the answer was cut off, the last call may be, too. Check
    /// [`is_incomplete`](Self::is_incomplete) before you run any.
    pub function_calls: Vec<FunctionCall>,
    /// The raw reply: a chat completion, or a response object for models that call functions
    /// through `/v1/responses`
    pub response: Value,
}

impl FunctionResponseResult {
    /// Whether the answer ended early, for example at a token limit or a content filter, or
    /// isn't finished yet, or doesn't say how it ended. So is a completed response with a message
    /// that was cut off or isn't finished.
    ///
    /// Its calls may be partial then, so they shouldn't be run. The client doesn't count them
    /// as pending.
    #[must_use]
    pub fn is_incomplete(&self) -> bool {
        // Only a response object has a status. Its output can be missing.
        if self.response["output"].is_array() || self.response["status"].is_string() {
            let output = self.response["output"].as_array();
            return self.response["status"] != "completed"
                || assistant_messages(output.map_or(&[], Vec::as_slice)).any(|m| is_cut_off(&m));
        }
        ended_early(self.response["choices"][0]["finish_reason"].as_str())
    }
}

impl FunctionsApi {
    /// Add the calls of a reply to the history
    pub(crate) fn update_conversation_state(&mut self, result: &FunctionResponseResult) {
        let timestamp = self.current_timestamp();

        for call in &result.function_calls {
            self.conversation_state
                .call_history
                .push(FunctionCallEvent::CallInitiated {
                    timestamp,
                    call: call.clone(),
                });
        }
    }

    /// Get current timestamp
    #[allow(clippy::unused_self)]
    pub(crate) fn current_timestamp(&self) -> u64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs()
    }
}
