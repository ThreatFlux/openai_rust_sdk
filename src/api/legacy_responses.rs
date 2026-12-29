//! Checks shared by the clients that take a Chat Completions shaped request and send it to
//! `POST /v1/responses`

use crate::error::{OpenAIError, Result};
use crate::models::gpt5::{ReasoningEffort, is_gpt6_model};
use crate::models::responses::ResponseRequest;
use crate::models::responses_v2::{
    CreateResponseRequest, ResponseObject, ResponseStatus, from_legacy_request,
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
/// and so does this function.
pub fn supported_effort(model: &str, effort: ReasoningEffort) -> ReasoningEffort {
    if effort == ReasoningEffort::Minimal && is_gpt6_model(model) {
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

/// Turn a reply that reports a failure into an error, as legacy results have no field for it.
pub fn ensure_answered(response: &ResponseObject) -> Result<()> {
    let outcome = match response.status {
        ResponseStatus::Failed => "failed",
        ResponseStatus::Cancelled => "was cancelled",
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
        message,
    })
}
