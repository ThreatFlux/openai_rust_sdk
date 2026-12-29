use crate::models::functions::FunctionCall;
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
    /// If the answer was cut off, the last call may be, too: `response` then has the
    /// `finish_reason` `length`, or the `status` `incomplete`.
    pub function_calls: Vec<FunctionCall>,
    /// The raw reply: a chat completion, or a response object for models that call functions
    /// through `/v1/responses`
    pub response: Value,
}

impl FunctionsApi {
    /// Update conversation state with function calls
    pub(crate) fn update_conversation_state(&mut self, result: &FunctionResponseResult) {
        let timestamp = self.current_timestamp();

        for call in &result.function_calls {
            self.conversation_state
                .pending_calls
                .insert(call.call_id.clone(), call.clone());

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
