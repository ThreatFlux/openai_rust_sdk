//! Checks shared by the clients that take a Chat Completions shaped request and send it to
//! `POST /v1/responses`

use crate::api::functions::check_calls;
use crate::error::{OpenAIError, Result, redact};
use crate::models::gpt5::{ReasoningEffort, gpt5_minor_version, is_gpt6_model};
use crate::models::responses::{
    ResponseFormat, ResponseRequest, ResponseResult, SchemaValidationResult,
};
use crate::models::responses_v2::{
    CreateResponseRequest, ResponseObject, ResponseStatus, from_legacy_request, read_calls,
    to_legacy_response,
};

/// Refuse a request with `stream: true`, whose reply a method that reads JSON can't parse.
pub fn reject_streaming(request: &ResponseRequest, instead: &str) -> Result<()> {
    if request.stream == Some(true) {
        return Err(OpenAIError::invalid_request(format!(
            "this method returns the whole response and can't stream; use {instead}"
        )));
    }
    Ok(())
}

/// The reasoning effort to send to a model.
///
/// The GPT-6 family does not accept `minimal`. OpenAI's migration guide replaces it with `low`,
/// and so does this function. It does the same for GPT-5.1 and later: `low` is safe there, while
/// OpenAI's API description doesn't say which models still take `minimal`.
pub fn supported_effort(model: &str, effort: ReasoningEffort) -> ReasoningEffort {
    if effort == ReasoningEffort::Minimal
        && (is_gpt6_model(model) || gpt5_minor_version(model).is_some())
    {
        ReasoningEffort::Low
    } else {
        effort
    }
}

/// Convert a request for the Responses API, with an effort that the model accepts.
pub fn to_modern_request(request: &ResponseRequest) -> CreateResponseRequest {
    let mut modern = from_legacy_request(request);
    if let Some(reasoning) = modern.reasoning.as_mut() {
        reasoning.effort = reasoning
            .effort
            .map(|effort| supported_effort(&modern.model, effort));
    }
    modern
}

/// Turn a reply that only holds an error into one. Some gateways send it with the status 200.
pub fn reject_error_reply(reply: &serde_json::Value) -> Result<()> {
    match error_text(reply) {
        Some(text) => Err(OpenAIError::ApiError {
            status: 200,
            message: redact(text),
        }),
        None => Ok(()),
    }
}

/// The message of a reply or stream chunk that holds an error
pub fn error_text(reply: &serde_json::Value) -> Option<String> {
    let error = &reply["error"];
    let text = error["message"].as_str().or_else(|| error.as_str());
    (!error.is_null()).then(|| text.map_or_else(|| error.to_string(), ToString::to_string))
}

/// The text of an answer. It is empty for a refusal, and an error if there is neither.
pub fn text_or_refusal(text: Option<String>, is_refusal: bool) -> Result<String> {
    text.filter(|text| !text.is_empty())
        .or_else(|| is_refusal.then(String::new))
        .ok_or_else(|| OpenAIError::parsing("the answer has no text"))
}

/// Turn a reply that reports a failure into an error, as legacy results have no field for it.
///
/// A complete reply with a call that can't be answered is an error too.
pub fn ensure_answered(response: &ResponseObject) -> Result<()> {
    let outcome = match response.status {
        ResponseStatus::Failed => "failed",
        ResponseStatus::Cancelled => "was cancelled",
        ResponseStatus::Completed => {
            let calls = read_calls(response).map_err(OpenAIError::parsing)?;
            return check_calls(&calls, None);
        }
        // The last call of an answer that was stopped may be partial.
        _ => return Ok(()),
    };
    let mut message = format!("response {} {outcome}", response.id);
    if let Some(error) = &response.error {
        for detail in [&error.code, &error.message].into_iter().flatten() {
            message.push_str(": ");
            message.push_str(detail);
        }
    }
    // The HTTP request itself succeeded.
    Err(OpenAIError::ApiError {
        status: 200,
        message: redact(message),
    })
}

/// Convert the reply to a request, with the structured output that the request asked for.
///
/// A response that failed or was cancelled is an error.
pub fn to_result(request: &ResponseRequest, response: &ResponseObject) -> Result<ResponseResult> {
    ensure_answered(response)?;
    let mut result = to_legacy_response(response);
    read_structured_output(&mut result, request.response_format.as_ref());
    Ok(result)
}

/// Parse and check each answer when the request asked for JSON
pub fn read_structured_output(result: &mut ResponseResult, format: Option<&ResponseFormat>) {
    let Some(format) = format else { return };
    for choice in &mut result.choices {
        let Some(content) = &choice.message.content else {
            continue;
        };
        if let Some(validation) = validate(content, format) {
            choice.message.structured_data.clone_from(&validation.data);
            choice.message.schema_validation = Some(validation);
        }
    }
}

/// Check an answer against the format, or return `None` for plain text
fn validate(content: &str, format: &ResponseFormat) -> Option<SchemaValidationResult> {
    let invalid = |error: String, data| SchemaValidationResult {
        is_valid: false,
        errors: vec![error],
        data,
    };
    if matches!(format, ResponseFormat::Text) {
        return None;
    }
    let data: serde_json::Value = match serde_json::from_str(content) {
        Ok(data) => data,
        Err(error) => return Some(invalid(format!("Invalid JSON: {error}"), None)),
    };
    let mut validation = match format {
        ResponseFormat::JsonSchema { json_schema, .. } => json_schema.validate(&data),
        _ if data.is_object() => SchemaValidationResult {
            is_valid: true,
            errors: Vec::new(),
            data: None,
        },
        _ => invalid("Response is not a JSON object".to_string(), None),
    };
    validation.data = Some(data);
    Some(validation)
}
