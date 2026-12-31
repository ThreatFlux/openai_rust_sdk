//! Conversions between the Chat Completions shaped types and the Responses API

use super::{
    BTreeMap, CreateResponseRequest, Instructions, Map, ResponseInput, ResponseItem,
    ResponseObject, ResponseStatus, ResponseUsage, Value, json,
};
use crate::models::functions::FunctionCall;
use crate::models::models::classification::base_model;
use crate::models::responses::response_types::ended_early;

/// Convert a legacy `ResponseRequest` (chat completions style) into a modern request
pub fn from_legacy_request(
    request: &crate::models::responses::ResponseRequest,
) -> CreateResponseRequest {
    let instructions = request
        .instructions
        .as_ref()
        .map(|text| Instructions::Text(text.clone()));

    let input = match &request.input {
        crate::models::responses::ResponseInput::Text(text) => ResponseInput::Text(text.clone()),
        crate::models::responses::ResponseInput::Messages(messages) => {
            ResponseInput::Messages(messages.clone())
        }
    };

    let mut modern = CreateResponseRequest {
        model: request.model.clone(),
        input,
        instructions,
        previous_response_id: request.previous_response_id.clone(),
        reasoning: request.reasoning.clone(),
        text: request.text.clone(),
        temperature: request.temperature,
        top_p: request.top_p,
        frequency_penalty: request.frequency_penalty,
        presence_penalty: request.presence_penalty,
        max_output_tokens: request.max_tokens,
        stream: request.stream,
        prompt: request.prompt.clone(),
        prompt_cache_key: request.prompt_cache_key.clone(),
        tools: request.tools.clone(),
        tool_choice: request.tool_choice.clone(),
        enhanced_tools: request.enhanced_tools.clone(),
        enhanced_tool_choice: request.enhanced_tool_choice.clone(),
        parallel_tool_calls: request.parallel_tool_calls,
        response_format: request.response_format.clone(),
        ..CreateResponseRequest::default()
    };

    if is_gpt5_model(&modern.model) && (request.stream.unwrap_or(false) || modern.stream.is_none())
    {
        modern.stream = Some(false);
    }

    modern
}

/// Convert token usage to the names of Chat Completions
fn legacy_usage(usage: &ResponseUsage) -> crate::models::responses::Usage {
    use crate::models::responses::Usage as LegacyUsage;

    LegacyUsage {
        prompt_tokens: usage.input_tokens,
        completion_tokens: usage.output_tokens,
        total_tokens: usage.total_tokens,
        prompt_tokens_details: usage.input_tokens_details.as_ref().map(|details| {
            crate::models::responses::usage_types::PromptTokenDetails {
                cached_tokens: details.cached_tokens,
                audio_tokens: details.audio_tokens,
            }
        }),
        completion_tokens_details: usage.output_tokens_details.as_ref().map(|details| {
            crate::models::responses::usage_types::CompletionTokenDetails {
                reasoning_tokens: details.reasoning_tokens,
                accepted_prediction_tokens: details.accepted_prediction_tokens,
                rejected_prediction_tokens: details.rejected_prediction_tokens,
                audio_tokens: details.audio_tokens,
            }
        }),
    }
}

/// Convert a modern `ResponseObject` into the legacy `ResponseResult` structure
pub fn to_legacy_response(response: &ResponseObject) -> crate::models::responses::ResponseResult {
    use crate::models::responses::{
        ResponseChoice as LegacyResponseChoice, ResponseOutput as LegacyResponseOutput,
        ResponseResult as LegacyResponseResult, ToolCall as LegacyToolCall,
    };

    let text = collect_legacy_text(response);
    let (tool_calls, function_calls) = extract_tool_and_function_calls(response);
    let finish_reason = legacy_finish_reason(response, !function_calls.is_empty());

    let legacy_tool_calls: Option<Vec<LegacyToolCall>> =
        (!tool_calls.is_empty()).then_some(tool_calls);
    let legacy_function_calls: Option<Vec<FunctionCall>> =
        (!function_calls.is_empty()).then_some(function_calls);

    let legacy_output = LegacyResponseOutput {
        content: text,
        refusal: collect_refusal(response),
        tool_calls: legacy_tool_calls,
        function_calls: legacy_function_calls,
        structured_data: None,
        schema_validation: None,
    };

    let choice = LegacyResponseChoice {
        index: 0,
        message: legacy_output,
        finish_reason: Some(finish_reason),
    };

    LegacyResponseResult {
        id: Some(response.id.clone()),
        object: response.object.clone(),
        created: response.created_at,
        model: response.model.clone().unwrap_or_default(),
        choices: vec![choice],
        usage: response.usage.as_ref().map(legacy_usage),
    }
}

/// The Chat Completions `finish_reason` that says the same as the response's status.
///
/// A reason without a counterpart there, such as `steered`, is passed on as it is. An
/// incomplete response keeps its reason even when it holds tool calls, since the last one may
/// be cut off. A response that isn't finished yet, such as one that runs in the background,
/// counts as incomplete too.
fn legacy_finish_reason(response: &ResponseObject, has_calls: bool) -> String {
    let reason = match response.status {
        ResponseStatus::Incomplete => match response
            .extra
            .get("incomplete_details")
            .and_then(|details| details.get("reason"))
            .and_then(Value::as_str)
        {
            Some("max_output_tokens") => "length",
            Some(known) if ended_early(known) => known,
            // A reason that this crate doesn't know must not look like a complete answer.
            _ => "incomplete",
        },
        ResponseStatus::Completed if has_calls => "tool_calls",
        ResponseStatus::Completed => "stop",
        _ => "incomplete",
    };
    reason.to_string()
}

/// Detects whether the request targets any GPT-5 family model.
fn is_gpt5_model(model: &str) -> bool {
    base_model(model.trim_start()).starts_with("gpt-5")
}

/// Prefer the aggregated output text and fall back to concatenating fragments.
fn collect_legacy_text(response: &ResponseObject) -> Option<String> {
    let mut text = response.output_text();
    if text.trim().is_empty() {
        let fallback = response.message_texts().collect::<String>();
        if !fallback.trim().is_empty() {
            text = fallback;
        }
    }

    if text.trim().is_empty() {
        None
    } else {
        Some(text)
    }
}

/// The refusal in a response, which replaces the text
fn collect_refusal(response: &ResponseObject) -> Option<String> {
    let parts = response.output.iter().flat_map(|item| &item.content);
    let refusal: String = parts
        .filter(|part| part.part_type == "refusal")
        .filter_map(|part| part.extra.get("refusal")?.as_str())
        .collect();
    (!refusal.is_empty()).then_some(refusal)
}

/// The call that an output item asks for, if it is one.
pub fn function_call_of(item: &ResponseItem) -> Option<FunctionCall> {
    extract_call_from_item(item, 0)
        .map(|call| FunctionCall::new(call.id, call.name, call.arguments_text))
}

/// Normalized representation of a tool or function call extracted from a response.
#[derive(Debug)]
struct ParsedCall {
    /// Unique identifier inferred for the call.
    id: String,
    /// Name of the tool or function requested by the model.
    name: String,
    /// Parsed JSON arguments supplied with the call.
    arguments_value: Value,
    /// Raw textual arguments supplied with the call when available.
    arguments_text: String,
}

/// Item type of a custom tool call, whose `input` is plain text.
const CUSTOM_TOOL_CALL: &str = "custom_tool_call";

/// Whether an output item asks the caller to run a function or custom tool.
fn is_call_item(item: &ResponseItem) -> bool {
    matches!(
        item.item_type.as_str(),
        "tool_call" | "function_call" | CUSTOM_TOOL_CALL
    )
}

/// Collects legacy tool and function calls from a modern response payload, in output order.
fn extract_tool_and_function_calls(
    response: &ResponseObject,
) -> (
    Vec<crate::models::responses::ToolCall>,
    Vec<crate::models::functions::FunctionCall>,
) {
    let mut calls: Vec<ParsedCall> = Vec::new();
    let mut positions: BTreeMap<String, usize> = BTreeMap::new();

    for (index, item) in response.output.iter().enumerate() {
        let Some(parsed) = extract_call_from_item(item, index) else {
            continue;
        };
        if let Some(&position) = positions.get(&parsed.id) {
            let call = &mut calls[position];
            call.name = parsed.name;
            if call.arguments_text.is_empty() {
                call.arguments_text = parsed.arguments_text;
            }
        } else {
            positions.insert(parsed.id.clone(), calls.len());
            calls.push(parsed);
        }
    }

    calls
        .into_iter()
        .map(|call| {
            let tool_call = crate::models::responses::ToolCall {
                id: call.id.clone(),
                name: call.name.clone(),
                arguments: call.arguments_value,
            };
            let function_call = crate::models::functions::FunctionCall {
                call_id: call.id,
                name: call.name,
                arguments: call.arguments_text,
            };
            (tool_call, function_call)
        })
        .unzip()
}

/// Extracts a parsed call from a single response item, normalizing identifiers and arguments.
fn extract_call_from_item(item: &ResponseItem, index: usize) -> Option<ParsedCall> {
    if !is_call_item(item) {
        return None;
    }

    if item.item_type == CUSTOM_TOOL_CALL {
        return custom_call(item, index);
    }

    // Older and proxied replies nest the call under one of these keys.
    let nested = ["tool_call", "function_call", "call"]
        .into_iter()
        .filter_map(|key| {
            item.extra
                .get(key)
                .filter(|value| value.is_object())
                .cloned()
        });
    let function = item
        .extra
        .get("function")
        .filter(|value| value.is_object())
        .map(|function| json!({"function": function}));
    let flat = (!item.extra.is_empty()).then(|| {
        let fields = item.extra.iter().map(|(k, v)| (k.clone(), v.clone()));
        Value::Object(fields.collect())
    });
    nested
        .chain(function)
        .chain(flat)
        .find_map(|payload| parse_call_payload(item, &payload, index))
}

/// Reads a call of a custom tool. Its input is text, even where it happens to be valid JSON.
fn custom_call(item: &ResponseItem, index: usize) -> Option<ParsedCall> {
    let input = item.extra.get("input")?.as_str()?.to_string();
    Some(ParsedCall {
        id: select_identifier(item, &Map::new(), None, index),
        name: item.extra.get("name")?.as_str()?.to_string(),
        arguments_value: Value::String(input.clone()),
        arguments_text: input,
    })
}

/// Parses the payload map for a tool/function call, returning a structured representation.
fn parse_call_payload(
    item: &ResponseItem,
    payload: &Value,
    fallback_index: usize,
) -> Option<ParsedCall> {
    let map = payload.as_object()?;

    if let Some(function_map) = map.get("function").and_then(|v| v.as_object())
        && let Some(name) = function_map.get("name").and_then(|v| v.as_str())
    {
        let (arguments_value, arguments_text) = normalize_arguments(function_map.get("arguments"));
        let identifier = select_identifier(item, map, Some(function_map), fallback_index);
        return Some(ParsedCall {
            id: identifier,
            name: name.to_string(),
            arguments_value,
            arguments_text,
        });
    }

    if let Some(name) = map.get("name").and_then(|v| v.as_str()) {
        let raw = ["arguments", "input", "payload"]
            .iter()
            .filter_map(|key| map.get(*key))
            .find(|value| !value.is_null());
        let (arguments_value, arguments_text) = normalize_arguments(raw);
        let identifier = select_identifier(item, map, None, fallback_index);
        return Some(ParsedCall {
            id: identifier,
            name: name.to_string(),
            arguments_value,
            arguments_text,
        });
    }

    None
}

/// Normalizes raw argument data into a JSON value alongside its string representation.
fn normalize_arguments(raw: Option<&Value>) -> (Value, String) {
    match raw {
        Some(Value::String(s)) => {
            if let Ok(parsed) = serde_json::from_str::<Value>(s) {
                (parsed, s.clone())
            } else {
                (Value::String(s.clone()), s.clone())
            }
        }
        Some(Value::Null) | None => (Value::Null, "null".to_string()),
        Some(value) => {
            let text = serde_json::to_string(value).unwrap_or_else(|_| value.to_string());
            (value.clone(), text)
        }
    }
}

/// Determines the most appropriate identifier for a tool/function call, falling back to order.
fn select_identifier(
    item: &ResponseItem,
    map: &Map<String, Value>,
    function_map: Option<&Map<String, Value>>,
    fallback_index: usize,
) -> String {
    let mut candidates: Vec<Option<&str>> = Vec::new();
    candidates.extend(
        ["id", "call_id", "tool_call_id"]
            .iter()
            .map(|key| map.get(*key).and_then(|v| v.as_str())),
    );

    if let Some(func) = function_map {
        candidates.extend(
            ["id", "call_id", "tool_call_id"]
                .iter()
                .map(|key| func.get(*key).and_then(|v| v.as_str())),
        );
    }

    candidates.push(item.extra.get("call_id").and_then(|v| v.as_str()));
    candidates.push(item.extra.get("tool_call_id").and_then(|v| v.as_str()));
    candidates.push(item.id.as_deref());

    for candidate in candidates.into_iter().flatten() {
        if !candidate.is_empty() {
            return candidate.to_string();
        }
    }

    format!("call_{}", fallback_index)
}

#[cfg(test)]
mod tests {
    use super::super::{HashMap, json};
    use super::*;

    #[test]
    fn extract_call_from_item_with_function_key() {
        let mut extra = HashMap::new();
        extra.insert(
            "function".to_string(),
            json!({"name": "greet", "arguments": "{\"who\":\"world\"}"}),
        );
        let item = ResponseItem {
            item_type: "function_call".to_string(),
            id: None,
            status: None,
            role: None,
            content: Vec::new(),
            extra,
        };
        let call = extract_call_from_item(&item, 0).expect("should parse");
        assert_eq!(call.name, "greet");
    }

    #[test]
    fn extract_call_from_item_with_call_key() {
        let mut extra = HashMap::new();
        extra.insert(
            "call".to_string(),
            json!({"name": "search", "arguments": "{}"}),
        );
        let item = ResponseItem {
            item_type: "tool_call".to_string(),
            id: None,
            status: None,
            role: None,
            content: Vec::new(),
            extra,
        };
        let call = extract_call_from_item(&item, 1).expect("should parse");
        assert_eq!(call.name, "search");
    }

    #[test]
    fn empty_arguments_do_not_hide_the_input() {
        let payload = json!({"name": "f", "arguments": null, "input": "{\"a\":1}"});
        let extra = payload.as_object().unwrap().clone().into_iter().collect();
        let item = ResponseItem {
            item_type: "tool_call".to_string(),
            id: None,
            status: None,
            role: None,
            content: Vec::new(),
            extra,
        };
        let call = extract_call_from_item(&item, 0).expect("should parse");
        assert_eq!(call.arguments_text, "{\"a\":1}");
    }
}
