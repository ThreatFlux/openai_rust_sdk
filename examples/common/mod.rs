//! Common utilities for example applications
//!
//! This module provides shared utilities used across multiple example applications
//! to reduce code duplication and improve maintainability.

use futures::StreamExt;
use openai_rust_sdk::api::batch::{Batch, BatchReport, BatchRequestCounts};
use openai_rust_sdk::api::functions::FunctionResponseResult;
use openai_rust_sdk::api::streaming::ResponseStream;
use openai_rust_sdk::models::responses::ResponseResult;
use openai_rust_sdk::models::responses_v2::{
    IncompleteReason, ResponseObject, ResponseStatus, ResponseStreamEvent,
};
use openai_rust_sdk::{OpenAIError, Timestamp};
use std::env;
use std::io::Write;
use std::sync::atomic::{AtomicUsize, Ordering};

/// The key in the environment, unless it's blank
fn api_key() -> Option<String> {
    env::var("OPENAI_API_KEY")
        .ok()
        .filter(|key| !key.trim().is_empty())
}

/// Get the `OpenAI` API key from the environment variable
///
/// # Returns
///
/// Returns the API key from the `OPENAI_API_KEY` environment variable
///
/// # Panics
///
/// Panics if the `OPENAI_API_KEY` environment variable is not set or is empty
///
/// # Example
///
/// ```rust
/// use common::get_api_key;
///
/// let api_key = get_api_key();
/// println!("API key loaded successfully");
/// ```
#[allow(dead_code)]
pub fn get_api_key() -> String {
    api_key().expect(
        "OPENAI_API_KEY environment variable must be set. \
        Please set it with: export OPENAI_API_KEY=your_api_key_here",
    )
}

/// Get the `OpenAI` API key from the environment variable with a custom error message
///
/// # Arguments
///
/// * `error_message` - Custom error message to display if the API key is not found
///
/// # Returns
///
/// Returns the API key from the `OPENAI_API_KEY` environment variable
///
/// # Panics
///
/// Panics if the `OPENAI_API_KEY` environment variable is not set or is empty,
/// displaying the custom error message
#[allow(dead_code)]
pub fn get_api_key_with_message(error_message: &str) -> String {
    api_key().expect(error_message)
}

/// Try to get the `OpenAI` API key from the environment variable
///
/// # Returns
///
/// Returns `Ok(api_key)` if the environment variable is set, or `Err(error_message)`
/// if it's not set or is empty
///
/// # Example
///
/// ```rust
/// use common::try_get_api_key;
///
/// match try_get_api_key() {
///     Ok(api_key) => println!("API key loaded: {}", api_key.len()),
///     Err(e) => {
///         eprintln!("Error: {}", e);
///         std::process::exit(1);
///     }
/// }
/// ```
#[allow(dead_code)]
pub fn try_get_api_key() -> Result<String, String> {
    api_key().ok_or_else(|| {
        "OPENAI_API_KEY environment variable not set. \
        Please set it with: export OPENAI_API_KEY=your_api_key_here"
            .to_string()
    })
}

/// Get the `OpenAI` API key or return a default value for testing
///
/// This function is useful for examples that might run in testing environments
/// where a real API key is not available.
///
/// # Arguments
///
/// * `default_key` - Default API key to use if the environment variable is not set
///
/// # Returns
///
/// Returns the API key from the environment variable, or the default key if not set
#[allow(dead_code)]
pub fn get_api_key_or_default(default_key: &str) -> String {
    api_key().unwrap_or_else(|| default_key.to_string())
}

/// A number of tokens. Zero stands for a reply without it, because no reply takes none.
#[allow(dead_code)]
pub fn show_tokens(tokens: u32) -> String {
    show((tokens > 0).then_some(tokens))
}

/// The tokens that an answer took, which a reply may leave out
#[allow(dead_code)]
pub fn show_usage(response: &ResponseResult) -> String {
    match &response.usage {
        Some(usage) if usage.total_tokens > 0 => format!(
            "{} (prompt: {}, completion: {})",
            usage.total_tokens, usage.prompt_tokens, usage.completion_tokens
        ),
        _ => "not reported".to_string(),
    }
}

/// A size in bytes, which a reply may leave out
#[allow(dead_code)]
pub fn show_bytes(bytes: Option<u64>) -> String {
    bytes.map_or_else(
        || "not reported".to_string(),
        |bytes| format!("{bytes} bytes"),
    )
}

/// Any other value that a reply may leave out
#[allow(dead_code)]
pub fn show<T: ToString>(value: Option<T>) -> String {
    value.map_or_else(|| "not reported".to_string(), |value| value.to_string())
}

/// A Unix time, which a reply may leave out
#[allow(dead_code)]
pub fn show_time(timestamp: Option<u64>) -> String {
    let Some(timestamp) = timestamp else {
        return "not reported".to_string();
    };
    i64::try_from(timestamp)
        .ok()
        .and_then(|seconds| Timestamp::from_second(seconds).ok())
        .map_or_else(
            || format!("Unix time {timestamp}"),
            |time| time.strftime("%Y-%m-%d %H:%M:%S UTC").to_string(),
        )
}

/// The numbers of requests of a batch. A reply may leave them out, and a new batch has none yet.
#[allow(dead_code)]
pub fn show_counts(counts: &BatchRequestCounts) -> String {
    if counts.total == 0 {
        return "not reported".to_string();
    }
    format!(
        "{} total, {} completed, {} failed",
        counts.total, counts.completed, counts.failed
    )
}

/// Say which files hold what is left of a batch that ended early
#[allow(dead_code)]
pub fn print_partial_files(batch: &Batch) {
    let shown = |id: &Option<String>| id.clone().unwrap_or_else(|| "none".to_string());
    println!("   Requests: {}", show_counts(&batch.request_counts));
    println!(
        "   File with the partial results: {}",
        shown(&batch.output_file_id)
    );
    println!(
        "   File with the errors of requests that failed or didn't run: {}",
        shown(&batch.error_file_id)
    );
}

/// Say how a completed batch went, from its downloaded files and its counts
#[allow(dead_code)]
pub fn batch_outcome(report: &BatchReport, counts: &BatchRequestCounts) -> String {
    let (failed, total) = (report.error_responses, report.total_responses);
    let missing = (counts.total as usize).saturating_sub(total);
    if total == 0 {
        "⚠️ The batch has no responses.".to_string()
    } else if missing > 0 || counts.failed as usize > failed {
        format!(
            "⚠️ The files hold {total} responses, {failed} of them errors, but the batch reports: {}.",
            show_counts(counts)
        )
    } else if failed == 0 {
        "🎉 Every request succeeded!".to_string()
    } else {
        format!("⚠️ {failed} of {total} requests gave no usable answer.")
    }
}

/// Calls that failed or gave no whole answer
static PROBLEMS: AtomicUsize = AtomicUsize::new(0);

/// How many calls failed or gave no whole answer, by the `print_` functions below
#[allow(dead_code)]
pub fn problems() -> usize {
    PROBLEMS.load(Ordering::Relaxed)
}

/// Why an answer isn't whole. `None` if the model finished it.
fn problem(response: &ResponseResult) -> Option<String> {
    let Some(choice) = response.choices.first() else {
        return Some("no answer".to_string());
    };
    let message = &choice.message;
    if let Some(refusal) = &message.refusal {
        return Some(format!("refused: {refusal}"));
    }
    if response.is_incomplete() {
        return Some(format!("cut off: {}", show(choice.finish_reason.as_ref())));
    }
    let text = message.content.as_deref().unwrap_or_default();
    let calls = message.function_calls.as_deref().unwrap_or_default();
    (text.trim().is_empty() && calls.is_empty()).then(|| "no text".to_string())
}

/// Whether an answer is whole: there is one, and it was neither refused nor cut off
#[allow(dead_code)]
pub fn is_whole(response: &ResponseResult) -> bool {
    problem(response).is_none()
}

/// The mark for the headline of an answer: ✅ only if it's whole
#[allow(dead_code)]
pub fn mark(response: &ResponseResult) -> &'static str {
    if is_whole(response) { "✅" } else { "⚠️" }
}

/// The text of an answer. It says so if the answer was refused or cut off, or has no text.
#[allow(dead_code)]
pub fn answer(response: &ResponseResult) -> String {
    answer_start(response, usize::MAX)
}

/// Like [`answer`], with only the first characters of a longer text
#[allow(dead_code)]
pub fn answer_start(response: &ResponseResult, limit: usize) -> String {
    let mut text = response.output_text();
    if let Some((end, _)) = text.char_indices().nth(limit) {
        text.truncate(end);
        text.push_str("...");
    }
    match problem(response) {
        Some(problem) if text.trim().is_empty() => format!("({problem})"),
        Some(problem) => format!("{text} ({problem})"),
        None if text.trim().is_empty() => "(no text)".to_string(),
        None => text,
    }
}

/// Like [`answer`], for a reply of the function calling methods
#[allow(dead_code)]
pub fn function_answer(response: &FunctionResponseResult) -> String {
    if let Some(refusal) = &response.refusal {
        return format!("(refused: {refusal})");
    }
    let text = response.content.as_deref().unwrap_or("(no text)");
    let note = if response.is_incomplete() {
        " (cut off)"
    } else {
        ""
    };
    format!("{text}{note}")
}

/// Print an answer after a label
#[allow(dead_code)]
pub fn print_answer(label: &str, response: &ResponseResult) {
    if !is_whole(response) {
        PROBLEMS.fetch_add(1, Ordering::Relaxed);
    }
    println!("{label}: {}", answer(response));
}

/// Say whether a call gave a whole answer
#[allow(dead_code)]
pub fn print_outcome(name: &str, response: &ResponseResult) {
    if let Some(problem) = problem(response) {
        PROBLEMS.fetch_add(1, Ordering::Relaxed);
        println!("⚠️ {name} gave no whole answer ({problem})");
    } else {
        println!("✅ {name} successful!");
    }
}

/// Say that a call failed
#[allow(dead_code)]
pub fn print_failure(name: &str, error: &OpenAIError) {
    PROBLEMS.fetch_add(1, Ordering::Relaxed);
    println!("❌ {name} failed: {error}");
}

/// Print an error of an example that also runs without a key, where every call fails
#[allow(dead_code)]
pub fn print_demo_error(error: &OpenAIError) {
    PROBLEMS.fetch_add(1, Ordering::Relaxed);
    if api_key().is_none() {
        println!("Error (expected in demo mode): {error}");
    } else {
        println!("❌ Error: {error}");
    }
}

/// How a streamed answer ended
#[allow(dead_code)]
pub struct Streamed {
    /// Text that arrived
    pub text: String,
    /// Number of chunks with text
    pub chunks: usize,
    /// Why the answer isn't whole. `None` if the model finished it.
    pub problem: Option<String>,
}

/// Print a streamed answer while it arrives
#[allow(dead_code)]
pub async fn print_stream(mut stream: ResponseStream) -> Streamed {
    let mut text = String::new();
    let mut chunks = 0;
    let mut refused = false;
    let problem = 'answer: loop {
        let chunk = match stream.next().await {
            Some(Ok(chunk)) => chunk,
            Some(Err(error)) => break Some(format!("streaming error: {error}")),
            None => break Some("the stream ended too early".to_string()),
        };
        for choice in chunk.choices {
            if let Some(content) = choice.delta.content {
                print!("{content}");
                std::io::stdout().flush().ok();
                text.push_str(&content);
                chunks += 1;
            }
            if let Some(refusal) = choice.delta.refusal {
                print!("{refusal}");
                std::io::stdout().flush().ok();
                refused = true;
            }
            match choice.finish_reason.as_deref() {
                None => {}
                Some(_) if refused => break 'answer Some("refused".to_string()),
                Some("stop") => break 'answer None,
                Some(reason) => break 'answer Some(format!("cut off: {reason}")),
            }
        }
    };
    println!();
    let problem = problem.or_else(|| text.trim().is_empty().then(|| "no text".to_string()));
    if problem.is_some() {
        PROBLEMS.fetch_add(1, Ordering::Relaxed);
    }
    Streamed {
        text,
        chunks,
        problem,
    }
}

/// Why a reply of the Responses API isn't a whole answer. `None` if it is.
#[allow(dead_code)]
pub fn response_problem(response: &ResponseObject) -> Option<String> {
    if let Some(refusal) = response.refusal() {
        return Some(format!("the model refused: {refusal}"));
    }
    match response.status {
        ResponseStatus::Completed => {
            let text = response.output_text();
            (text.trim().is_empty()).then(|| "the answer has no text".to_string())
        }
        ResponseStatus::Failed => {
            let error = response.error.as_ref();
            let message = error.and_then(|error| error.message.as_ref());
            Some(format!("the response failed: {}", show(message)))
        }
        ResponseStatus::Incomplete => {
            let reason = response.incomplete_reason();
            let reason = reason.as_ref().map(IncompleteReason::as_str);
            Some(format!("the answer was cut off: {}", show(reason)))
        }
        _ => Some(format!("the answer isn't finished: {:?}", response.status)),
    }
}

/// Whether an event ends a stream of the Responses API: with the whole answer, or with the reason
/// why there is none. `None` if the stream goes on.
#[allow(dead_code)]
pub fn stream_end(event: ResponseStreamEvent) -> Option<Result<ResponseObject, String>> {
    let problem = match event {
        ResponseStreamEvent::ResponseCompleted { response, .. }
        | ResponseStreamEvent::ResponseIncomplete { response, .. }
        | ResponseStreamEvent::ResponseFailed { response, .. } => {
            return Some(response_problem(&response).map_or(Ok(response), Err));
        }
        ResponseStreamEvent::RefusalDone { refusal, .. } => format!("the model refused: {refusal}"),
        ResponseStreamEvent::StreamError { error, .. } => {
            format!("stream error: {}", show(error.message))
        }
        _ => return None,
    };
    Some(Err(problem))
}

/// What to add to the number of items on a page of a list that goes on
#[allow(dead_code)]
pub const fn page_note(has_more: bool) -> &'static str {
    if has_more {
        " on this page (there are more)"
    } else {
        ""
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};
    use std::env;
    use std::sync::Mutex;

    static ENV_LOCK: Mutex<()> = Mutex::new(());
    /// Held by the tests that change `PROBLEMS`
    static PROBLEMS_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

    #[test]
    fn missing_values_are_not_shown_as_zero() {
        assert_eq!(show_bytes(None), "not reported");
        assert_eq!(show_bytes(Some(0)), "0 bytes");
        assert_eq!(show(None::<u32>), "not reported");
        assert_eq!(show_tokens(0), "not reported");
        assert_eq!(show_tokens(7), "7");
        assert_eq!(show(Some(0)), "0");
        assert_eq!(show_time(None), "not reported");
        assert_eq!(show_time(Some(0)), "1970-01-01 00:00:00 UTC");
        assert_eq!(show_time(Some(1_798_700_000)), "2026-12-31 06:53:20 UTC");
        assert_eq!(show_time(Some(u64::MAX)), format!("Unix time {}", u64::MAX));
    }

    #[test]
    fn a_batch_without_counts_is_not_a_success() {
        let mut counts = BatchRequestCounts::default();
        assert_eq!(show_counts(&counts), "not reported");
        (counts.total, counts.completed, counts.failed) = (3, 1, 2);
        assert_eq!(show_counts(&counts), "3 total, 1 completed, 2 failed");

        let mut report = BatchReport::default();
        let none = BatchRequestCounts::default();
        assert!(batch_outcome(&report, &none).starts_with("⚠️"));
        report.add_successful_response(1, false);
        let whole = "🎉 Every request succeeded!";
        assert_eq!(batch_outcome(&report, &none), whole);
        // The files lack the requests that failed.
        assert!(batch_outcome(&report, &counts).starts_with("⚠️"));
        (counts.total, counts.failed) = (1, 0);
        assert_eq!(batch_outcome(&report, &counts), whole);
        report.add_error_response(None);
        assert_eq!(
            batch_outcome(&report, &counts),
            "⚠️ 1 of 2 requests gave no usable answer."
        );
    }

    /// An answer as the API sends it
    fn reply(message: Value, finish_reason: &str) -> ResponseResult {
        let choice = json!({"index": 0, "message": message, "finish_reason": finish_reason});
        serde_json::from_value(json!({"choices": [choice]})).unwrap()
    }

    #[test]
    fn missing_usage_is_not_shown_as_zero() {
        let mut response = reply(json!({"content": "Hi"}), "stop");
        assert_eq!(show_usage(&response), "not reported");
        response.usage = Some(serde_json::from_value(json!({})).unwrap());
        assert_eq!(show_usage(&response), "not reported");
        let usage = json!({"prompt_tokens": 2, "completion_tokens": 1, "total_tokens": 3});
        response.usage = Some(serde_json::from_value(usage).unwrap());
        assert_eq!(show_usage(&response), "3 (prompt: 2, completion: 1)");
    }

    #[test]
    fn a_whole_answer_is_shown_as_it_is() {
        let whole = reply(json!({"content": "Größe"}), "stop");
        assert!(is_whole(&whole));
        assert_eq!(mark(&whole), "✅");
        assert_eq!(answer(&whole), "Größe");
        assert_eq!(answer_start(&whole, 3), "Grö...");
        assert_eq!(answer_start(&whole, 5), "Größe");
    }

    #[test]
    fn an_answer_with_only_calls_is_whole() {
        let call = json!({"id": "1", "call_id": "1", "name": "f", "arguments": "{}"});
        let calls = reply(json!({"function_calls": [call]}), "tool_calls");
        assert!(is_whole(&calls));
        assert_eq!(answer(&calls), "(no text)");
    }

    #[test]
    fn other_answers_say_what_is_wrong() {
        let cases = [
            (json!({"content": "Rust is"}), "Rust is (cut off: length)"),
            (json!({}), "(cut off: length)"),
            (json!({"refusal": "I can't"}), "(refused: I can't)"),
        ];
        for (message, text) in cases {
            let response = reply(message, "length");
            assert!(!is_whole(&response));
            assert_eq!(mark(&response), "⚠️");
            assert_eq!(answer(&response), text);
        }
        let long = reply(json!({"content": "Rust is"}), "length");
        assert_eq!(answer_start(&long, 4), "Rust... (cut off: length)");
        assert_eq!(answer(&reply(json!({}), "stop")), "(no text)");
        assert!(!is_whole(&reply(json!({}), "stop")));

        let none: ResponseResult = serde_json::from_value(json!({})).unwrap();
        assert!(!is_whole(&none));
        assert_eq!(answer(&none), "(no answer)");
    }

    #[test]
    fn function_answers_say_what_is_wrong() {
        let shown = |content: Option<&str>, refusal: Option<&str>, response: Value| {
            function_answer(&FunctionResponseResult {
                content: content.map(str::to_string),
                refusal: refusal.map(str::to_string),
                function_calls: Vec::new(),
                response,
            })
        };
        let whole = || json!({"choices": [{"finish_reason": "stop"}]});
        assert_eq!(shown(Some("Hi"), None, whole()), "Hi");
        assert_eq!(shown(None, None, whole()), "(no text)");
        assert_eq!(shown(None, Some("no"), whole()), "(refused: no)");
        assert_eq!(shown(Some("Hi"), None, json!({})), "Hi (cut off)");
        let cut_off = json!({"status": "incomplete", "output": []});
        assert_eq!(shown(Some("Hi"), None, cut_off), "Hi (cut off)");
    }

    #[test]
    fn events_of_the_responses_api_end_with_an_answer_or_a_problem() {
        let end = |event: Value| stream_end(serde_json::from_value(event).unwrap());
        let ends = |kind: &str, status: &str, parts: Value, more: Value| {
            let mut response = json!({"id": "resp_1", "object": "response", "created_at": 1,
                "status": status, "model": "m", "output": [{"type": "message", "id": "msg_1",
                    "role": "assistant", "status": status, "content": parts}]});
            for (name, value) in more.as_object().unwrap() {
                response[name] = value.clone();
            }
            end(json!({"type": kind, "sequence_number": 1, "response": response})).unwrap()
        };
        let part = |text: &str| json!({"type": "output_text", "text": text, "annotations": []});

        let parts = json!([part("One, "), part("two")]);
        let whole = ends("response.completed", "completed", parts, json!({})).unwrap();
        assert_eq!(whole.output_text(), "One, two");
        let refused = json!([{"type": "refusal", "refusal": "No"}]);
        let refused = ends("response.completed", "completed", refused, json!({}));
        assert_eq!(refused.unwrap_err(), "the model refused: No");
        let empty = ends(
            "response.completed",
            "completed",
            json!([part(" ")]),
            json!({}),
        );
        assert_eq!(empty.unwrap_err(), "the answer has no text");

        let reason = json!({"incomplete_details": {"reason": "steered"}});
        let cut = ends(
            "response.incomplete",
            "incomplete",
            json!([part("On")]),
            reason,
        );
        assert_eq!(cut.unwrap_err(), "the answer was cut off: steered");
        let error = json!({"error": {"code": "server_error", "message": "boom"}});
        let failed = ends("response.failed", "failed", json!([]), error);
        assert_eq!(failed.unwrap_err(), "the response failed: boom");
        let queued = ends("response.completed", "queued", json!([]), json!({}));
        assert_eq!(queued.unwrap_err(), "the answer isn't finished: Queued");

        let place = json!({"sequence_number": 1, "item_id": "msg_1", "output_index": 0,
            "content_index": 0, "refusal": "No", "delta": "On", "logprobs": []});
        let event = |kind: &str| {
            let mut event = place.clone();
            event["type"] = json!(kind);
            end(event)
        };
        let refused = event("response.refusal.done").unwrap();
        assert_eq!(refused.unwrap_err(), "the model refused: No");
        assert!(event("response.output_text.delta").is_none());
    }

    #[tokio::test]
    async fn a_stream_is_whole_only_if_the_model_finished() {
        let _lock = PROBLEMS_LOCK.lock().await;
        let cases = [
            (json!({"content": "Hi"}), Some("stop"), None),
            (
                json!({"content": "Hi"}),
                Some("length"),
                Some("cut off: length"),
            ),
            (json!({"refusal": "No"}), Some("stop"), Some("refused")),
            (json!({}), Some("stop"), Some("no text")),
            (json!({"content": " \n"}), Some("stop"), Some("no text")),
            (
                json!({"content": "Hi"}),
                None,
                Some("the stream ended too early"),
            ),
        ];
        for (delta, finish_reason, problem) in cases {
            let choice = json!({"index": 0, "delta": delta, "finish_reason": finish_reason});
            let chunk = json!({
                "id": "1", "object": "chat.completion.chunk", "created": 0, "model": "m",
                "choices": [choice]
            });
            let chunk = serde_json::from_value(chunk).unwrap();
            let ended = print_stream(Box::pin(futures::stream::iter([Ok(chunk)]))).await;
            assert_eq!(ended.problem.as_deref(), problem);
        }
    }

    #[test]
    fn problems_are_counted() {
        let _lock = PROBLEMS_LOCK.blocking_lock();
        let before = problems();
        print_answer("Answer", &reply(json!({"content": "Rust is"}), "length"));
        print_outcome("Test", &reply(json!({"refusal": "I can't"}), "stop"));
        print_failure("Test", &OpenAIError::streaming("closed"));
        assert_eq!(problems(), before + 3);
        print_outcome("Test", &reply(json!({"content": "Hi"}), "stop"));
        assert_eq!(problems(), before + 3);
    }

    #[test]
    fn a_page_is_not_shown_as_the_whole_list() {
        assert_eq!(page_note(false), "");
        assert_eq!(page_note(true), " on this page (there are more)");
    }

    #[test]
    fn test_get_api_key_or_default() {
        let _lock = ENV_LOCK.lock().unwrap();
        // Remove the env var if it exists for this test
        let original = env::var("OPENAI_API_KEY").ok();
        // These tests run in isolation and restore the process environment below.
        // nosemgrep: rust.lang.security.unsafe-usage.unsafe-usage -- test-only serialized environment setup
        unsafe { env::remove_var("OPENAI_API_KEY") };

        let result = get_api_key_or_default("test-key");
        assert_eq!(result, "test-key");

        // Restore original value if it existed
        if let Some(original_key) = original {
            // nosemgrep: rust.lang.security.unsafe-usage.unsafe-usage -- test-only serialized environment restoration
            unsafe { env::set_var("OPENAI_API_KEY", original_key) };
        }
    }

    #[test]
    fn test_try_get_api_key_with_key() {
        let _lock = ENV_LOCK.lock().unwrap();
        let original = env::var("OPENAI_API_KEY").ok();
        // nosemgrep: rust.lang.security.unsafe-usage.unsafe-usage -- test-only serialized environment setup
        unsafe { env::set_var("OPENAI_API_KEY", "test-key") };
        let result = try_get_api_key();
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), "test-key");
        match original {
            // nosemgrep: rust.lang.security.unsafe-usage.unsafe-usage -- test-only serialized environment restoration
            Some(original_key) => unsafe { env::set_var("OPENAI_API_KEY", original_key) },
            // nosemgrep: rust.lang.security.unsafe-usage.unsafe-usage -- test-only serialized environment restoration
            None => unsafe { env::remove_var("OPENAI_API_KEY") },
        }
    }
}
