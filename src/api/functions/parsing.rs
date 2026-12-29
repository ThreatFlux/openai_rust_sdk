use crate::api::common::ApiClientConstructors;
use crate::api::legacy_responses::{ensure_answered, reject_streaming, to_modern_request};
use crate::api::responses::ResponsesApi;
use crate::constants::endpoints;
use crate::error::{OpenAIError, Result};
use crate::models::functions::{FunctionCallOutput, Tool, ToolChoice};
use crate::models::gpt5::{is_gpt6_model, is_reasoning_model};
use crate::models::responses::{ResponseInput, ResponseRequest};
use crate::models::responses_v2::{ResponseInput as ItemInput, ResponseObject, to_legacy_response};
use serde_json::{Value, json};

use super::client::{FunctionConfig, FunctionsApi};
use super::extraction::parse_tool_calls;
use super::helpers::FunctionResponseResult;
use super::turns::{Turn, chat_outputs, response_outputs};

/// Whether a model has to call functions through `/v1/responses`.
///
/// Chat Completions refuses functions for GPT-6 Astra, GPT-6.1 Sol and GPT-6.1 Terra. For GPT-6
/// Sol and Luna, and for GPT-5.4 and later, it takes them only without reasoning.
fn needs_responses(model: &str) -> bool {
    let minor = model
        .trim_start()
        .strip_prefix("gpt-5.")
        .and_then(|rest| rest.split('-').next())
        .and_then(|minor| minor.parse::<u32>().ok());
    is_gpt6_model(model) || minor.is_some_and(|minor| minor >= 4)
}

/// The Chat Completions form of a tool choice, where custom tools are sent as functions
fn chat_tool_choice(choice: &ToolChoice) -> Value {
    let function = |name: &str| json!({"type": "function", "function": {"name": name}});
    match choice {
        ToolChoice::Function(selection) => function(&selection.name),
        ToolChoice::AllowedTools(selection) => {
            let names = selection.allowed_tools.iter();
            let tools: Vec<_> = names.map(|name| function(name)).collect();
            json!({"type": "allowed_tools", "allowed_tools": {"mode": "auto", "tools": tools}})
        }
        simple => json!(simple),
    }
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
        let mut payload = self.chat_payload(request)?;
        payload["messages"] = json!(messages);
        self.add_function_config(&mut payload, request, config)?;
        let raw = self
            .http_client
            .post(endpoints::CHAT_COMPLETIONS, &payload)
            .await?;
        let result = self.parse_function_response(raw)?;
        let turn = Turn::from_chat(messages, &result.response);
        Ok((result, turn))
    }

    /// The request without tools, in the Chat Completions format
    fn chat_payload(&self, request: &ResponseRequest) -> Result<Value> {
        ResponsesApi::from_http_client(self.http_client.clone()).to_openai_format(request)
    }

    /// The conversation that a request sends to Chat Completions, starting with its instructions
    pub(crate) fn chat_messages(&self, request: &ResponseRequest) -> Result<Vec<Value>> {
        let mut messages = match self.chat_payload(request)?["messages"].take() {
            Value::Array(messages) => messages,
            _ => Vec::new(),
        };
        // `to_openai_format` adds instructions to text input only.
        if let (ResponseInput::Messages(_), Some(instructions)) =
            (&request.input, &request.instructions)
        {
            messages.insert(0, json!({"role": "system", "content": instructions}));
        }
        Ok(messages)
    }

    /// Add tools and the options for reasoning models to a Chat Completions request
    fn add_function_config(
        &self,
        payload: &mut Value,
        request: &ResponseRequest,
        config: &FunctionConfig,
    ) -> Result<()> {
        if let Some(tools) = tools(request, config, None) {
            payload["tools"] = json!(self.serialize_tools(&tools)?);
        }
        if let Some(choice) = config.tool_choice.as_ref().or(request.tool_choice.as_ref()) {
            payload["tool_choice"] = chat_tool_choice(choice);
        }
        if let Some(parallel) = config
            .parallel_function_calls
            .or(request.parallel_tool_calls)
        {
            payload["parallel_tool_calls"] = json!(parallel);
        }
        if is_reasoning_model(&request.model)
            && let Some(effort) = request.reasoning.as_ref().and_then(|config| config.effort)
        {
            payload["reasoning_effort"] = json!(effort);
        }
        Ok(())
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

        let content = message
            .get("content")
            .and_then(|v| v.as_str())
            .map(std::string::ToString::to_string);

        let tool_calls = message
            .get("tool_calls")
            .and_then(|v| v.as_array())
            .map(|calls| parse_tool_calls(calls))
            .transpose()?
            .unwrap_or_default();

        Ok(FunctionResponseResult {
            content,
            function_calls: tool_calls,
            response,
        })
    }
}

/// The tools of a call, from the configuration or else the request, with strict mode filled in
fn tools(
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
