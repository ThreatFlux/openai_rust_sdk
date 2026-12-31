use crate::error::{OpenAIError, Result};
use crate::models::functions::{FunctionCall, FunctionCallOutput};
use serde_json::{Value, json};
use std::collections::{HashSet, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// Most replies with unanswered calls to remember
const MAX_OPEN_TURNS: usize = 256;

/// What the API needs to see again next to the results of the calls in a reply
#[derive(Debug, Clone)]
pub enum Turn {
    /// A stored response of the Responses API
    Response {
        /// ID of the response
        id: String,
        /// IDs of the calls that went to custom tools
        custom_calls: HashSet<String>,
    },
    /// A chat completion
    Chat {
        /// The conversation, up to and including the message that makes the calls
        messages: Vec<Value>,
    },
}

impl Turn {
    /// Read the turn from the reply of the Responses API
    pub fn from_response(response: &Value) -> Result<Self> {
        let id = response["id"]
            .as_str()
            .ok_or_else(|| OpenAIError::parsing("No id in response"))?;
        let custom_calls = response["output"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|item| item["type"] == "custom_tool_call")
            .filter_map(|item| item["call_id"].as_str().map(str::to_string))
            .collect();
        Ok(Self::Response {
            id: id.to_string(),
            custom_calls,
        })
    }

    /// Add the message of a chat completion to the messages it answers
    pub fn from_chat(mut messages: Vec<Value>, completion: &Value) -> Self {
        let message = &completion["choices"][0]["message"];
        messages.push(json!({
            "role": "assistant",
            "content": message["content"],
            "tool_calls": message["tool_calls"],
        }));
        Self::Chat { messages }
    }
}

/// Input items that answer calls of the Responses API
pub fn response_outputs(results: &[FunctionCallOutput], custom_calls: &HashSet<String>) -> Value {
    results
        .iter()
        .map(|result| {
            let kind = if custom_calls.contains(&result.call_id) {
                "custom_tool_call_output"
            } else {
                "function_call_output"
            };
            json!({"type": kind, "call_id": result.call_id, "output": result.output})
        })
        .collect()
}

/// Messages that answer calls of a chat completion
pub fn chat_outputs(results: &[FunctionCallOutput]) -> impl Iterator<Item = Value> {
    results.iter().map(
        |result| json!({"role": "tool", "tool_call_id": result.call_id, "content": result.output}),
    )
}

/// Turns with their calls, oldest first
type OpenTurns = VecDeque<(Vec<FunctionCall>, Turn)>;

/// Whether each result answers one of the calls
fn belong_to(results: &[FunctionCallOutput], calls: &[FunctionCall]) -> bool {
    results
        .iter()
        .all(|result| calls.iter().any(|call| call.call_id == result.call_id))
}

/// Whether the results answer every call, each once
fn answer_all(results: &[FunctionCallOutput], calls: &[FunctionCall]) -> bool {
    let once = |call: &FunctionCall| {
        let answers = results.iter().filter(|r| r.call_id == call.call_id);
        answers.count() == 1
    };
    belong_to(results, calls) && calls.iter().all(once)
}

/// Refuse results that don't answer every call of a reply, each once. The API needs them together.
pub fn check_results(results: &[FunctionCallOutput], calls: &[FunctionCall]) -> Result<()> {
    if answer_all(results, calls) {
        return Ok(());
    }
    let ids: Vec<_> = calls.iter().map(|call| call.call_id.as_str()).collect();
    Err(OpenAIError::invalid_request(format!(
        "send one result for each call of the reply together: {}",
        ids.join(", ")
    )))
}

/// Replies whose calls wait for results. Clones share them, since `OpenAIClient` works on a
/// clone of its client in each call.
#[derive(Debug, Clone, Default)]
pub struct TurnMemory(Arc<Mutex<OpenTurns>>);

impl TurnMemory {
    /// Lock the memory. A panic elsewhere can't leave it half changed.
    fn lock(&self) -> MutexGuard<'_, OpenTurns> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Remember a reply with calls
    pub fn remember(&self, calls: Vec<FunctionCall>, turn: Turn) {
        let mut turns = self.lock();
        if turns.len() == MAX_OPEN_TURNS {
            turns.pop_front();
        }
        turns.push_back((calls, turn));
    }

    /// The calls of all remembered replies
    pub fn calls(&self) -> Vec<FunctionCall> {
        let turns = self.lock();
        turns.iter().flat_map(|(calls, _)| calls.clone()).collect()
    }

    /// Whether no call waits for a result
    pub fn is_empty(&self) -> bool {
        self.lock().is_empty()
    }

    /// Forget every reply
    pub fn clear(&self) {
        self.lock().clear();
    }

    /// Find the newest reply whose calls these results answer. They have to answer all of them.
    pub fn find(&self, results: &[FunctionCallOutput]) -> Result<Turn> {
        let turns = self.lock();
        let newest = |matches: fn(&[FunctionCallOutput], &[FunctionCall]) -> bool| {
            turns.iter().rfind(|(calls, _)| matches(results, calls))
        };
        let (calls, turn) = newest(answer_all)
            .or_else(|| newest(belong_to))
            .ok_or_else(|| {
                OpenAIError::invalid_request(
                    "this client has no open reply that made all of these calls; \
                     pass the reply to submit_function_results_to",
                )
            })?;
        check_results(results, calls)?;
        Ok(turn.clone())
    }

    /// Forget the newest reply that made the calls, once their results were accepted
    pub fn forget(&self, results: &[FunctionCallOutput]) {
        let mut turns = self.lock();
        let position = turns
            .iter()
            .rposition(|(calls, _)| answer_all(results, calls));
        if let Some(position) = position {
            turns.remove(position);
        }
    }
}
