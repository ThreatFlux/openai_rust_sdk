use crate::error::{OpenAIError, Result};
use crate::models::functions::{FunctionCall, FunctionCallOutput};
use serde_json::{Value, json};
use std::collections::{HashSet, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use super::helpers::FunctionResponseResult;

/// Most replies with unanswered calls to remember
const MAX_OPEN_TURNS: usize = 256;

/// What the API needs to see again next to the results of the calls in a reply
#[derive(Debug, Clone, PartialEq)]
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

/// A reply whose calls wait for results
#[derive(Debug)]
struct OpenTurn {
    /// Tells the reply apart from others, which can have calls with the same IDs
    key: u64,
    /// ID that the API gave the reply
    reply_id: Option<String>,
    /// The calls
    calls: Vec<FunctionCall>,
    /// What to send with their results
    turn: Turn,
}

/// The replies whose calls wait for results
#[derive(Debug, Default)]
struct OpenTurns {
    /// Key of the next reply
    next_key: u64,
    /// The replies, oldest first
    turns: VecDeque<OpenTurn>,
}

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
    pub fn remember(&self, result: &FunctionResponseResult, turn: Turn) {
        let mut open = self.lock();
        if open.turns.len() == MAX_OPEN_TURNS {
            open.turns.pop_front();
        }
        let key = open.next_key;
        open.next_key += 1;
        open.turns.push_back(OpenTurn {
            key,
            reply_id: reply_id(result),
            calls: result.function_calls.clone(),
            turn,
        });
    }

    /// The calls of all remembered replies
    pub fn calls(&self) -> Vec<FunctionCall> {
        let open = self.lock();
        open.turns.iter().flat_map(|t| t.calls.clone()).collect()
    }

    /// Whether no call waits for a result
    pub fn is_empty(&self) -> bool {
        self.lock().turns.is_empty()
    }

    /// Forget every reply
    pub fn clear(&self) {
        self.lock().turns.clear();
    }

    /// Find the newest reply whose calls these results answer, with its key. They have to answer
    /// all of them.
    pub fn find(&self, results: &[FunctionCallOutput]) -> Result<(u64, Turn)> {
        let open = self.lock();
        let newest = |matches: fn(&[FunctionCallOutput], &[FunctionCall]) -> bool| {
            open.turns.iter().rfind(|t| matches(results, &t.calls))
        };
        let found = newest(answer_all)
            .or_else(|| newest(belong_to))
            .ok_or_else(|| {
                OpenAIError::invalid_request(
                    "this client has no open reply that made all of these calls; \
                     pass the reply to submit_function_results_to",
                )
            })?;
        check_results(results, &found.calls)?;
        Ok((found.key, found.turn.clone()))
    }

    /// The key of this very reply, if it is remembered. Another reply can have calls with the
    /// same IDs.
    pub fn key_of(&self, result: &FunctionResponseResult, turn: &Turn) -> Option<u64> {
        let id = reply_id(result);
        let open = self.lock();
        let same = |t: &&OpenTurn| {
            t.reply_id == id
                && same_calls(&t.calls, &result.function_calls)
                && (id.is_some() || t.turn == *turn)
        };
        open.turns.iter().rfind(same).map(|t| t.key)
    }

    /// Forget a reply, once the results of its calls were accepted
    pub fn forget(&self, key: u64) {
        self.lock().turns.retain(|t| t.key != key);
    }
}

/// The ID that the API gave a reply
fn reply_id(result: &FunctionResponseResult) -> Option<String> {
    let id = result.response["id"].as_str().filter(|id| !id.is_empty());
    id.map(ToString::to_string)
}

/// Whether two replies made the same calls
fn same_calls(a: &[FunctionCall], b: &[FunctionCall]) -> bool {
    let same = |(a, b): (&FunctionCall, &FunctionCall)| {
        a.call_id == b.call_id && a.name == b.name && a.arguments == b.arguments
    };
    a.len() == b.len() && a.iter().zip(b).all(same)
}
