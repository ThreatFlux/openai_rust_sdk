//! Helper functions and utilities for batch processing
//!
//! This module contains utility functions for YARA processing, report generation,
//! and other helper operations used in batch processing workflows.

use crate::api::base::HttpClient;
use crate::api::functions::extraction::{check_calls, parse_tool_calls};
use crate::error::{OpenAIError, Result, read_value};
use crate::models::functions::FunctionCall;
use crate::models::responses::response_types::ended_early;
use crate::models::responses_v2::{ResponseItem, assistant_messages, is_unfinished};
use serde_json::Value;
use std::collections::HashSet;
use std::path::{Component, Path};
use tokio::fs;

use super::reports::BatchReport;
use super::types::YaraRuleInfo;
use super::yara::YaraProcessor;

/// Helper operations for batch processing
pub struct BatchHelpers<'a> {
    /// HTTP client for making API requests
    pub http_client: &'a HttpClient,
}

impl<'a> BatchHelpers<'a> {
    /// Creates a new BatchHelpers instance
    pub fn new(http_client: &'a HttpClient) -> Self {
        Self { http_client }
    }

    /// Processes batch results and extracts YARA rules from responses.
    ///
    /// Replies that failed, were refused or were cut off give no rule. The report of
    /// [`generate_batch_report`](Self::generate_batch_report) counts them.
    ///
    /// # Errors
    ///
    /// A rule whose custom ID an earlier line has too is an error, whatever that line holds. The
    /// report counts it as a `duplicate`. So is a custom ID that can't name a file. Nothing is
    /// written then.
    pub async fn process_yara_results(
        &self,
        results_file: &Path,
        output_dir: &Path,
    ) -> Result<usize> {
        self.ensure_output_directory(output_dir).await?;
        let content = crate::helpers::read_string(results_file).await?;

        let mut rules = Vec::new();
        let mut ids = HashSet::new();
        for line in content.lines() {
            let Some(parsed) = read_line(line) else {
                continue;
            };
            let is_first = reserve_id(&mut ids, &parsed);
            let Some(rule_info) = yara_rule(&parsed) else {
                continue;
            };
            check_file_name(&rule_info.custom_id)?;
            if !is_first {
                return Err(OpenAIError::FileError(format!(
                    "The custom ID {:?} of a rule is also that of an earlier line",
                    rule_info.custom_id
                )));
            }
            rules.push(rule_info);
        }
        for rule_info in &rules {
            let path = output_dir.join(format!("{}.yar", rule_info.custom_id));
            crate::helpers::write_string(&path, &rule_info.rule_content).await?;
        }

        Ok(rules.len())
    }

    /// Generates a comprehensive report from batch results.
    ///
    /// A reply that was refused or cut off counts as an error, with `refusal` or its finish
    /// reason as the type. One without any answer counts as `empty`, and one with tool calls that
    /// can't be answered as `invalid_tool_calls`. A line or a message that
    /// can't be read, or a reply without a custom ID, counts as `unreadable`, and a second line
    /// with the same custom ID as `duplicate`. Any other error counts with its own code or type.
    ///
    /// # Errors
    ///
    /// Returns an error if one of the files can't be read or the report can't be written.
    pub async fn generate_batch_report(
        &self,
        results_file: &Path,
        errors_file: Option<&Path>,
        report_path: &Path,
    ) -> Result<BatchReport> {
        let mut report = BatchReport::new();

        let mut ids = HashSet::new();

        self.analyze_results_file(&mut report, &mut ids, results_file)
            .await?;
        self.analyze_errors_file(&mut report, &mut ids, errors_file)
            .await?;

        let report_text = report.generate_report_text();
        crate::helpers::write_string(report_path, &report_text).await?;

        Ok(report)
    }

    /// Ensures the output directory exists
    async fn ensure_output_directory(&self, output_dir: &Path) -> Result<()> {
        fs::create_dir_all(output_dir).await.map_err(|e| {
            OpenAIError::FileError(format!(
                "Failed to create YARA rules directory {}: {}",
                output_dir.display(),
                e
            ))
        })
    }

    /// Analyzes the results file and updates the report
    async fn analyze_results_file(
        &self,
        report: &mut BatchReport,
        ids: &mut HashSet<String>,
        results_file: &Path,
    ) -> Result<()> {
        let content = crate::helpers::read_string(results_file).await?;

        for line in content.lines() {
            self.process_result_line(report, ids, line);
        }

        Ok(())
    }

    /// Processes a single result line and updates the report
    fn process_result_line(&self, report: &mut BatchReport, ids: &mut HashSet<String>, line: &str) {
        let Some(parsed) = parse_line(report, ids, line) else {
            return;
        };
        if !is_filled(&parsed["custom_id"]) {
            // Nobody can tell which request it answers.
            report.add_error_response(Some("unreadable".to_string()));
            return;
        }

        if request_failed(&parsed) {
            report.add_error_response(error_code(&parsed));
        } else if let Some(reason) = unusable_answer(&parsed) {
            report.add_error_response(Some(reason));
        } else {
            // Not every reply has text, such as embeddings or a chat reply with only tool calls
            let text = reply_text(&parsed).unwrap_or_default();
            let has_yara = YaraProcessor::extract_yara_rule(&text).is_some();
            report.add_successful_response(text.chars().count(), has_yara);
        }
    }

    /// Analyzes the errors file and updates the report
    async fn analyze_errors_file(
        &self,
        report: &mut BatchReport,
        ids: &mut HashSet<String>,
        errors_file: Option<&Path>,
    ) -> Result<()> {
        let Some(errors_path) = errors_file else {
            return Ok(());
        };

        let error_content = crate::helpers::read_string(errors_path).await?;

        for line in error_content.lines() {
            self.process_error_line(report, ids, line);
        }

        Ok(())
    }

    /// Processes a single error line and updates the report
    fn process_error_line(&self, report: &mut BatchReport, ids: &mut HashSet<String>, line: &str) {
        let Some(parsed) = parse_line(report, ids, line) else {
            return;
        };

        report.add_error_response(error_code(&parsed));
    }
}

/// Check a custom ID, which comes from the results file and must not lead out of the directory
fn check_file_name(custom_id: &str) -> Result<()> {
    let mut parts = Path::new(custom_id).components();
    if matches!(
        (parts.next(), parts.next()),
        (Some(Component::Normal(name)), None) if name == custom_id
    ) {
        return Ok(());
    }
    Err(OpenAIError::FileError(format!(
        "Custom ID {custom_id:?} can't be used as a file name"
    )))
}

/// Read a line of a batch file, which is a JSON object
fn read_line(line: &str) -> Option<Value> {
    serde_json::from_str(line).ok().filter(Value::is_object)
}

/// Remember the custom ID of a line. Returns whether no earlier line has it.
fn reserve_id(ids: &mut HashSet<String>, line: &Value) -> bool {
    // Errors of a batch as a whole have no ID.
    line["custom_id"]
        .as_str()
        .filter(|id| !id.is_empty())
        .is_none_or(|id| ids.insert(id.to_string()))
}

/// The rule in the answer of a results line
fn yara_rule(line: &Value) -> Option<YaraRuleInfo> {
    let id = line["custom_id"].as_str()?;
    // The text of a failed request may be cut off or wrong.
    if request_failed(line) || unusable_answer(line).is_some() {
        return None;
    }
    let rule = YaraProcessor::extract_yara_rule(&reply_text(line)?)?;
    Some(YaraRuleInfo::new(id.to_string(), rule))
}

/// Read a line for the report, which counts one that can't be read, or that has the custom ID of
/// an earlier line, as an error.
fn parse_line(report: &mut BatchReport, ids: &mut HashSet<String>, line: &str) -> Option<Value> {
    if line.trim().is_empty() {
        return None;
    }
    let Some(parsed) = read_line(line) else {
        report.add_error_response(Some("unreadable".to_string()));
        return None;
    };
    if !reserve_id(ids, &parsed) {
        report.add_error_response(Some("duplicate".to_string()));
        return None;
    }
    Some(parsed)
}

/// Why the answer in a batch output line can't be used, although the request ran: `refusal`, the
/// reason why it was cut off, `invalid_tool_calls`, or `empty` if there is none
fn unusable_answer(line: &Value) -> Option<String> {
    let empty = || Some("empty".to_string());
    let Some(body) = line
        .pointer("/response/body")
        .filter(|body| body.is_object())
    else {
        return empty();
    };
    let (refused, reason, has_answer) = if let Some(choices) = body.get("choices") {
        read_choice(&choices[0])
    } else if body["object"] == "response" || body.get("output").is_some() {
        read_output(body)
    } else {
        return read_other(body);
    };
    if refused {
        return Some("refusal".to_string());
    }
    if reason.is_some() {
        return reason;
    }
    if has_answer || reply_text(line).is_some_and(|text| !text.trim().is_empty()) {
        None
    } else {
        empty()
    }
}

/// Whether a choice of a chat completion holds a refusal, why it was cut off, and whether it
/// holds something else than text
fn read_choice(choice: &Value) -> (bool, Option<String>, bool) {
    if !choice.is_object() {
        return (false, None, false);
    }
    let message = &choice["message"];
    let reason = choice["finish_reason"].as_str();
    let reason = ended_early(reason).then(|| reason.unwrap_or("incomplete").to_string());
    // The older form of a call, which has no ID. It counts only without calls of the newer form.
    let has_no_calls = match &message["tool_calls"] {
        Value::Null => true,
        Value::Array(calls) => calls.is_empty(),
        _ => false,
    };
    let call = Some(&message["function_call"]).filter(|call| has_no_calls && !call.is_null());
    let has_function_call =
        call.is_some_and(|call| is_filled(&call["name"]) && call["arguments"].is_string());
    let calls = parse_tool_calls(choice);
    let is_broken = if call.is_some() {
        !has_function_call
    } else {
        calls.is_err()
    };
    let reason = reason.or_else(|| is_broken.then(invalid_calls));
    let has_other = calls.is_ok_and(|calls| !calls.is_empty())
        || has_function_call
        || is_filled(&message["audio"]["data"]);
    (message["refusal"].is_string(), reason, has_other)
}

/// The error type of an answer with calls that the client can't answer
fn invalid_calls() -> String {
    "invalid_tool_calls".to_string()
}

/// Whether a value is a text that isn't empty
fn is_filled(value: &Value) -> bool {
    value.as_str().is_some_and(|text| !text.is_empty())
}

/// The same as [`read_choice`] for a reply of the Responses API. Its output can be missing.
fn read_output(body: &Value) -> (bool, Option<String>, bool) {
    let output = body["output"].as_array().map_or(&[][..], Vec::as_slice);
    let messages: Vec<_> = assistant_messages(output).collect();
    let mut parts = messages.iter().filter_map(|m| m["content"].as_array());
    let refused = parts.any(|parts| parts.iter().any(|part| part["type"] == "refusal"));
    let has_other = output.iter().any(|item| is_answer(item, output));
    // Every response has a status.
    let status = body["status"].as_str().map(|_| unfinished(body));
    let reason = status.unwrap_or_else(|| Some("incomplete".to_string()));
    let reason = reason.or_else(|| response_calls(output).is_none().then(invalid_calls));
    // The status of the response doesn't cover its items.
    let is_partial = messages.iter().any(|message| is_unfinished(message))
        || output.iter().any(|item| {
            let is_image = item["type"] == "image_generation_call";
            (is_image || is_answer(item, output)) && is_unfinished(item)
        });
    let reason = reason.or_else(|| is_partial.then(|| "incomplete".to_string()));
    // A client that isn't for batches can't read such a reply either.
    let mut items = messages.iter().map(|m| read_value::<ResponseItem>(m));
    let is_unreadable = items.any(|item| item.is_err());
    let reason = reason.or_else(|| is_unreadable.then(|| "unreadable".to_string()));
    (refused, reason, has_other)
}

/// Why a reply with a status isn't complete. `None` if it is, or has no status.
fn unfinished(body: &Value) -> Option<String> {
    let status = body["status"].as_str().filter(|s| *s != "completed")?;
    let reason = body
        .pointer("/incomplete_details/reason")
        .and_then(Value::as_str);
    Some(reason.unwrap_or(status).to_string())
}

/// Why a reply of another endpoint, such as embeddings, moderations or images, can't be used
fn read_other(body: &Value) -> Option<String> {
    let items = body.get("data").or_else(|| body.get("results"));
    let usable = match items.map(Value::as_array) {
        Some(items) => items.is_some_and(|items| !items.is_empty() && items.iter().all(is_result)),
        // Only a video has a status instead of results.
        None => body["status"] == "completed",
    };
    unfinished(body).or_else(|| (!usable).then(|| "empty".to_string()))
}

/// Whether an item holds an embedding, an image or the result of a moderation
fn is_result(item: &Value) -> bool {
    let numbers = item["embedding"].as_array();
    item["flagged"].is_boolean()
        || numbers
            .is_some_and(|numbers| !numbers.is_empty() && numbers.iter().all(Value::is_number))
        || ["embedding", "b64_json", "url"]
            .iter()
            .any(|part| is_filled(&item[part]))
}

/// Whether an item of a response is an answer by itself: a generated image, or something that the
/// client has to do. Hosted tools only prepare an answer.
fn is_answer(item: &Value, output: &[Value]) -> bool {
    match item["type"].as_str() {
        Some("image_generation_call") => is_filled(&item["result"]),
        Some("mcp_approval_request") => is_filled(&item["id"]),
        _ => is_open_call(item, output),
    }
}

/// Whether an item is a call that the client has to answer. One that the API ran itself comes with
/// its output.
fn is_open_call(item: &Value, output: &[Value]) -> bool {
    let is_output = |item: &Value| {
        item["type"]
            .as_str()
            .is_some_and(|t| t.ends_with("_output"))
    };
    let mut outputs = output.iter().filter(|other| is_output(other));
    item["type"].is_string()
        && !is_output(item)
        && is_filled(&item["call_id"])
        && !outputs.any(|other| other["call_id"] == item["call_id"])
}

/// The calls of functions and custom tools in the output of a response. `None` if the client can't
/// answer them, because one is cut off or lacks a part, or two have the same ID.
fn response_calls(output: &[Value]) -> Option<Vec<FunctionCall>> {
    let mut calls = Vec::new();
    for item in output {
        let input = match item["type"].as_str() {
            Some("function_call") => &item["arguments"],
            Some("custom_tool_call") => &item["input"],
            _ => continue,
        };
        if is_unfinished(item) || !is_filled(&item["call_id"]) || !is_filled(&item["name"]) {
            return None;
        }
        let (id, name) = (item["call_id"].as_str()?, item["name"].as_str()?);
        calls.push(FunctionCall::new(id, name, input.as_str()?));
    }
    check_calls(&calls, None).is_ok().then_some(calls)
}

/// Whether the request of a batch output line failed. A successful line has an `error`
/// field as well, set to null. So has a reply of the Responses API, unless it failed. Its
/// `status` tells as well.
fn request_failed(line: &Value) -> bool {
    let status = line
        .pointer("/response/status_code")
        .and_then(Value::as_u64);
    ["/error", "/response/body/error"]
        .iter()
        .any(|path| line.pointer(path).is_some_and(|error| !error.is_null()))
        || status.is_some_and(|status| !(200..300).contains(&status))
        || matches!(
            line.pointer("/response/body/status")
                .and_then(Value::as_str),
            Some("failed" | "cancelled")
        )
}

/// Error code of a batch output line, or else the type of the error. `error` is null when
/// the request ran and the API refused it. The reply then holds the error. A line about a batch
/// that failed as a whole is the error itself.
fn error_code(line: &Value) -> Option<String> {
    let paths = [
        "/error/code",
        "/response/body/error/code",
        "/code",
        "/error/type",
        "/response/body/error/type",
    ];
    paths
        .iter()
        .find_map(|path| line.pointer(path)?.as_str())
        .map(ToString::to_string)
}

/// Text of a reply in a batch output line, from any endpoint that generates text
fn reply_text(line: &Value) -> Option<String> {
    let body = line.pointer("/response/body")?;
    let chat = body
        .pointer("/choices/0/message/content")
        .or_else(|| body.pointer("/choices/0/text"))
        .and_then(Value::as_str);
    if let Some(text) = chat {
        return Some(text.to_string());
    }
    let output = body.get("output")?.as_array()?;
    let parts: Vec<_> = assistant_messages(output)
        .filter_map(|message| read_value::<ResponseItem>(message).ok())
        .flat_map(|message| message.text_fragments())
        .collect();
    (!parts.is_empty()).then(|| parts.concat())
}
