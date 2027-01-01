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
use std::ffi::{OsStr, OsString};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use tempfile::{NamedTempFile, TempPath};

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

/// Say how a completed batch went, from its downloaded files and its counts. A batch with
/// requests that gave no answer counts as a problem.
#[allow(dead_code)]
pub fn batch_outcome(report: &BatchReport, counts: &BatchRequestCounts) -> String {
    let (failed, total) = (report.error_responses, report.total_responses);
    let missing = (counts.total as usize).saturating_sub(total);
    if total == 0 || missing > 0 || failed > 0 || counts.failed > 0 {
        count_problem();
    }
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
        format!("⚠️ {failed} of {total} responses hold no usable answer.")
    }
}

/// Create a directory for results that stay on the disk. If the name is taken, the new one has a
/// number in its name, such as `output-2`. So it holds only what this run puts there.
#[allow(dead_code)]
pub fn new_dir(name: impl AsRef<Path>) -> std::io::Result<PathBuf> {
    new_path(name.as_ref(), |path| std::fs::create_dir(path))
}

/// Create something under the first free name
fn new_path(
    name: &Path,
    mut create: impl FnMut(&Path) -> std::io::Result<()>,
) -> std::io::Result<PathBuf> {
    let stem = name.file_stem().unwrap_or_default().to_string_lossy();
    let extension = name.extension().unwrap_or_default();
    let mut path = name.to_path_buf();
    let mut number = 1;
    loop {
        match create(&path) {
            Ok(()) => return Ok(path),
            Err(error) if error.kind() == ErrorKind::AlreadyExists && number < 1000 => {
                number += 1;
                path = name.with_file_name(format!("{stem}-{number}."));
                path.set_extension(extension);
            }
            Err(error) => return Err(error),
        }
    }
}

/// A file for a result that is still to come. Create it before the request that costs money, so
/// that a wrong name is found in time.
///
/// Until [`save`](Self::save), the file has a random name next to the final one. So no file of
/// yours is ever overwritten or removed, also none that appears in the meantime.
pub struct ResultFile {
    /// Removed if it is dropped
    file: NamedTempFile,
    path: PathBuf,
}

#[allow(dead_code)]
impl ResultFile {
    /// Create the file. The error has the name in it.
    pub fn new(name: &str) -> std::io::Result<Self> {
        let path = PathBuf::from(name);
        // `file_name` ignores a separator or `/.` at the end, which only a directory can have.
        let file_name = path.file_name().and_then(OsStr::to_str);
        let file = if file_name.is_some_and(|file_name| name.ends_with(file_name)) {
            Self::create_next_to(&path)
        } else {
            let problem = "this isn't the name of a file";
            Err(std::io::Error::new(ErrorKind::InvalidFilename, problem))
        };
        let file = file.map_err(|error| {
            let problem = format!("can't create the file {name}: {error}");
            std::io::Error::new(error.kind(), problem)
        })?;
        Ok(Self { file, path })
    }

    fn create_next_to(path: &Path) -> std::io::Result<NamedTempFile> {
        let mut prefix = path.file_stem().unwrap_or_default().to_os_string();
        prefix.push(".");
        let mut suffix = OsString::new();
        if let Some(extension) = path.extension() {
            suffix.push(".");
            suffix.push(extension);
        }
        let mut builder = tempfile::Builder::new();
        builder.prefix(&prefix).suffix(&suffix);
        // Like any new file, and not only for you to read
        #[cfg(unix)]
        builder.permissions(std::os::unix::fs::PermissionsExt::from_mode(0o666));
        builder.tempfile_in(path.parent().unwrap_or(path))
    }

    /// Write the result, and give the file its name. If that is taken, the file gets a number, such
    /// as `speech-2.wav`. Returns its path, which is the random one if it can't be renamed.
    pub fn save(self, content: &[u8]) -> std::io::Result<PathBuf> {
        let Self { mut file, path } = self;
        file.write_all(content)?;
        let mut pending = Some(file.into_temp_path());
        let saved = new_path(&path, |path| {
            let Some(file) = pending.take() else {
                return Err(ErrorKind::NotFound.into());
            };
            file.persist_noclobber(path).map_err(|failed| {
                pending = Some(failed.path);
                failed.error
            })
        });
        // Some file systems can't rename it like that. The result isn't lost then.
        match (saved, pending.map(TempPath::keep)) {
            (Err(error), Some(Ok(kept))) if kept.exists() => {
                println!(
                    "⚠️ The result can't be renamed to {}: {error}",
                    path.display()
                );
                Ok(kept)
            }
            (saved, _) => saved,
        }
    }
}

/// Calls that failed or gave no whole answer
static PROBLEMS: AtomicUsize = AtomicUsize::new(0);

/// Held by the tests that change `PROBLEMS`
#[cfg(test)]
pub static PROBLEMS_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// How many calls failed or gave no whole answer, by the functions below
#[allow(dead_code)]
pub fn problems() -> usize {
    PROBLEMS.load(Ordering::Relaxed)
}

/// Count a step that failed
#[allow(dead_code)]
pub fn count_problem() {
    PROBLEMS.fetch_add(1, Ordering::Relaxed);
}

/// Print a line about a step that failed, and count it
#[allow(dead_code)]
pub fn print_problem(line: impl std::fmt::Display) {
    count_problem();
    println!("{line}");
}

/// Count a part of an example that ended with an error, so that the parts after it still run
#[allow(dead_code)]
pub fn check_part<E: std::fmt::Display>(name: &str, result: Result<(), E>) {
    if let Err(error) = result {
        print_problem(format_args!("❌ {name} failed: {error}"));
    }
}

/// Print the last line of an example, or how many steps failed if any did
#[allow(dead_code)]
pub fn print_end(line: &str) {
    match failed_steps(problems()) {
        None => println!("\n{line}"),
        Some(steps) => println!("\n⚠️ {steps} failed or gave no whole answer."),
    }
}

/// The number of failed steps in words, or `None` without one
fn failed_steps(problems: usize) -> Option<String> {
    match problems {
        0 => None,
        1 => Some("1 step".to_string()),
        problems => Some(format!("{problems} steps")),
    }
}

/// The end of an example. It is an error if a step before it failed, so that a script which runs
/// the example sees that too.
#[allow(dead_code)]
pub fn finish() -> Result<(), String> {
    outcome(problems(), api_key().is_some())
}

/// What [`finish`] returns
fn outcome(problems: usize, has_key: bool) -> Result<(), String> {
    let Some(steps) = failed_steps(problems) else {
        return Ok(());
    };
    let hint = if has_key {
        ""
    } else {
        ". OPENAI_API_KEY is not set"
    };
    Err(format!("{steps} failed or gave no whole answer{hint}"))
}

/// Whether the API says that something doesn't exist. Any other error, such as a wrong key, is not
/// the answer to that question.
#[allow(dead_code)]
pub const fn is_not_found(error: &OpenAIError) -> bool {
    matches!(
        error,
        OpenAIError::Api {
            status_code: 404,
            ..
        } | OpenAIError::ApiError { status: 404, .. }
    )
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

/// Like [`answer`], and count an answer that isn't whole
#[allow(dead_code)]
pub fn checked_answer(response: &ResponseResult) -> String {
    if !is_whole(response) {
        count_problem();
    }
    answer(response)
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

/// Like [`checked_answer`], for a reply of the function calling methods
#[allow(dead_code)]
pub fn function_answer(response: &FunctionResponseResult) -> String {
    let text = response.content.as_deref();
    let text = text.filter(|text| !text.trim().is_empty());
    let has_answer = text.is_some() || !response.function_calls.is_empty();
    if response.refusal.is_some() || response.is_incomplete() || !has_answer {
        count_problem();
    }
    if let Some(refusal) = &response.refusal {
        return format!("(refused: {refusal})");
    }
    let text = text.unwrap_or("(no text)");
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
    println!("{label}: {}", checked_answer(response));
}

/// Say whether a call gave a whole answer
#[allow(dead_code)]
pub fn print_outcome(name: &str, response: &ResponseResult) {
    if let Some(problem) = problem(response) {
        print_problem(format_args!("⚠️ {name} gave no whole answer ({problem})"));
    } else {
        println!("✅ {name} successful!");
    }
}

/// Say that a call failed
#[allow(dead_code)]
pub fn print_failure(name: &str, error: &OpenAIError) {
    print_problem(format_args!("❌ {name} failed: {error}"));
}

/// Print an error of an example that also runs without a key, where every call fails
#[allow(dead_code)]
pub fn print_demo_error(error: &OpenAIError) {
    if api_key().is_none() {
        print_problem(format_args!("Error (expected in demo mode): {error}"));
    } else {
        print_problem(format_args!("❌ Error: {error}"));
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
        count_problem();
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
        ResponseStatus::Completed if response.has_partial_message() => {
            Some("the answer was cut off".to_string())
        }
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
mod tests;
