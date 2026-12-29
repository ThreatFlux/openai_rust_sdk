use crate::api::common::ApiClientConstructors;
use crate::api::legacy_responses::{ensure_answered, reject_streaming, to_modern_request};
use crate::api::responses::ResponsesApi;
use crate::constants::endpoints;
use crate::error::{OpenAIError, Result};
use crate::models::functions::{FunctionCallOutput, Tool};
use crate::models::gpt5::{gpt5_minor_version, is_gpt6_model};
use crate::models::models::classification::base_model;
use crate::models::responses::ResponseRequest;
use crate::models::responses_v2::{ResponseInput as ItemInput, ResponseObject, to_legacy_response};
use serde_json::{Value, json};

use super::client::{FunctionConfig, FunctionsApi};
use super::extraction::parse_tool_calls;
use super::helpers::FunctionResponseResult;
use super::turns::{Turn, chat_outputs, response_outputs};

/// Name parts of the models that OpenAI offers only through `/v1/responses`
const RESPONSES_ONLY: &[&str] = &["codex", "pro", "cyber", "daybreak", "rosalind", "research"];

/// Whether a model has to call functions through `/v1/responses`.
///
/// Chat Completions refuses functions for GPT-6 Astra, GPT-6.1 Sol and GPT-6.1 Terra. For GPT-6
/// Sol and Luna, and for GPT-5.4 and later, it takes them only without reasoning. Pro, Codex
/// and similar variants aren't available there at all.
pub(crate) fn needs_responses(model: &str) -> bool {
    let model = base_model(model.trim_start());
    let minor = gpt5_minor_version(model);
    // Other vendors' models behind a compatible server may only have Chat Completions.
    let is_openai = ["gpt-", "o1", "o3", "o4"]
        .iter()
        .any(|prefix| model.starts_with(prefix));
    is_gpt6_model(model)
        || minor.is_some_and(|minor| minor >= 4)
        || is_openai && model.split('-').any(|part| RESPONSES_ONLY.contains(&part))
}

impl FunctionsApi {
    /// Send a request, or the results of an earlier turn's calls, to the model's endpoint
    pub(crate) async fn ask(
        &self,
        request: &ResponseRequest,
        config: &FunctionConfig,
        answer: Option<(&Turn, &[FunctionCallOutput])>,
    ) -> Result<(FunctionResponseResult, Turn)> {
        let messages = match answer {
            Some((Turn::Response { id, custom_calls }, results)) => {
                let outputs = response_outputs(results, custom_calls);
                return self
                    .ask_responses(request, config, Some((id, outputs)))
                    .await;
            }
            Some((Turn::Chat { messages }, results)) => messages
                .iter()
                .cloned()
                .chain(chat_outputs(results))
                .collect(),
            None if needs_responses(&request.model) => {
                return self.ask_responses(request, config, None).await;
            }
            None => self.chat_messages(request)?,
        };
        self.ask_chat(request, config, messages).await
    }

    /// Ask through `/v1/responses`, going on from an earlier response if given
    async fn ask_responses(
        &self,
        request: &ResponseRequest,
        config: &FunctionConfig,
        previous: Option<(&String, Value)>,
    ) -> Result<(FunctionResponseResult, Turn)> {
        reject_streaming(request, "ResponsesApiV2::stream_response")?;
        let mut modern = to_modern_request(request);
        if let Some((id, outputs)) = previous {
            modern.previous_response_id = Some(id.clone());
            modern.input = ItemInput::Raw(outputs);
        }
        // Unlike Chat Completions, this endpoint may apply strict mode when `strict` is absent.
        modern.tools = tools(request, config, Some(false));
        modern.tool_choice = config.tool_choice.clone().or(modern.tool_choice);
        modern.parallel_tool_calls = config
            .parallel_function_calls
            .or(modern.parallel_tool_calls);

        let raw: Value = self
            .http_client
            .post("/v1/responses", &modern.to_payload()?)
            .await?;
        let response: ResponseObject = serde_json::from_value(raw.clone())?;
        ensure_answered(&response)?;
        let turn = Turn::from_response(&raw)?;
        let message = to_legacy_response(&response).choices.remove(0).message;
        let result = FunctionResponseResult {
            content: message.content,
            refusal: message.refusal,
            function_calls: message.function_calls.unwrap_or_default(),
            response: raw,
        };
        Ok((result, turn))
    }

    /// Ask through Chat Completions
    async fn ask_chat(
        &self,
        request: &ResponseRequest,
        config: &FunctionConfig,
        messages: Vec<Value>,
    ) -> Result<(FunctionResponseResult, Turn)> {
        reject_streaming(request, "StreamingApi::create_function_stream")?;
        let mut request = request.clone();
        request.tools = tools(&request, config, None);
        request.tool_choice = config.tool_choice.clone().or(request.tool_choice);
        request.parallel_tool_calls = config
            .parallel_function_calls
            .or(request.parallel_tool_calls);
        let mut payload = self.chat_payload(&request)?;
        payload["messages"] = json!(messages);
        let raw = self
            .http_client
            .post(endpoints::CHAT_COMPLETIONS, &payload)
            .await?;
        let result = self.parse_function_response(raw)?;
        let turn = Turn::from_chat(messages, &result.response);
        Ok((result, turn))
    }

    /// The request in the Chat Completions format
    fn chat_payload(&self, request: &ResponseRequest) -> Result<Value> {
        ResponsesApi::from_http_client(self.http_client.clone()).to_openai_format(request)
    }

    /// The conversation that a request sends to Chat Completions, starting with its instructions
    pub(crate) fn chat_messages(&self, request: &ResponseRequest) -> Result<Vec<Value>> {
        Ok(match self.chat_payload(request)?["messages"].take() {
            Value::Array(messages) => messages,
            _ => Vec::new(),
        })
    }

    /// Parse the function response from the API
    pub(crate) fn parse_function_response(
        &self,
        response: Value,
    ) -> Result<FunctionResponseResult> {
        let choices = response
            .get("choices")
            .and_then(|v| v.as_array())
            .ok_or_else(|| OpenAIError::parsing("No choices in response"))?;

        let first_choice = choices
            .first()
            .ok_or_else(|| OpenAIError::parsing("No choices in response"))?;

        let message = first_choice
            .get("message")
            .ok_or_else(|| OpenAIError::parsing("No message in choice"))?;

        let text = |field: &str| {
            message
                .get(field)
                .and_then(Value::as_str)
                .map(ToString::to_string)
        };

        let tool_calls = message
            .get("tool_calls")
            .and_then(|v| v.as_array())
            .map(|calls| parse_tool_calls(calls))
            .transpose()?
            .unwrap_or_default();

        Ok(FunctionResponseResult {
            content: text("content"),
            refusal: text("refusal"),
            function_calls: tool_calls,
            response,
        })
    }
}

/// The tools of a call, from the configuration or else the request, with strict mode filled in
pub(crate) fn tools(
    request: &ResponseRequest,
    config: &FunctionConfig,
    default_strict: Option<bool>,
) -> Option<Vec<Tool>> {
    let mut tools = if config.tools.is_empty() {
        request.tools.clone()?
    } else {
        config.tools.clone()
    };
    for tool in &mut tools {
        if let Tool::Function { function } = tool {
            function.strict = function.strict.or(config.strict_mode).or(default_strict);
        }
    }
    (!tools.is_empty()).then_some(tools)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn models_that_need_the_responses_endpoint_are_recognised() {
        for model in [
            "gpt-6-luna",
            "gpt-5.4-nano",
            "gpt-5.3-codex",
            "gpt-5.2-pro-2025-12-11",
            "o3-pro",
            "ft:gpt-5.4-nano:org::id",
        ] {
            assert!(needs_responses(model), "{model}");
        }
        for model in [
            "gpt-5.2",
            "gpt-5",
            "o3",
            "ft:gpt-4.1:pro::id",
            "gemini-2.5-pro",
        ] {
            assert!(!needs_responses(model), "{model}");
        }
    }
}
