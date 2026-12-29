use crate::constants::endpoints;
use crate::error::{OpenAIError, Result};
use serde_json::{Value, json};

use super::client::{FunctionConfig, FunctionsApi};
use super::extraction::parse_tool_calls;
use super::helpers::FunctionResponseResult;

impl FunctionsApi {
    /// Build the API request payload
    pub(crate) fn build_payload(
        &self,
        request: &crate::models::responses::ResponseRequest,
    ) -> Result<Value> {
        let mut payload = json!({
            "model": request.model,
            "messages": self.convert_input_to_messages(&request.input)?,
        });

        if let Some(temp) = request.temperature {
            payload["temperature"] = json!(temp);
        }
        if let Some(max_tokens) = request.max_tokens {
            payload["max_tokens"] = json!(max_tokens);
        }
        if let Some(stream) = request.stream {
            payload["stream"] = json!(stream);
        }

        Ok(payload)
    }

    /// Add function calling configuration to the payload
    pub(crate) fn add_function_config(
        &self,
        payload: &mut Value,
        config: &FunctionConfig,
    ) -> Result<()> {
        if !config.tools.is_empty() {
            payload["tools"] = json!(self.serialize_tools(&config.tools)?);
        }

        if let Some(ref tool_choice) = config.tool_choice {
            payload["tool_choice"] = json!(tool_choice);
        }

        if let Some(parallel) = config.parallel_function_calls {
            payload["parallel_tool_calls"] = json!(parallel);
        }

        Ok(())
    }

    /// Convert input to messages format
    #[allow(clippy::unused_self)]
    #[allow(clippy::unnecessary_wraps)]
    #[allow(clippy::match_same_arms)]
    pub(crate) fn convert_input_to_messages(
        &self,
        input: &crate::models::responses::ResponseInput,
    ) -> Result<Vec<Value>> {
        match input {
            crate::models::responses::ResponseInput::Text(text) => Ok(vec![json!({
                "role": "user",
                "content": text
            })]),
            crate::models::responses::ResponseInput::Messages(messages) => Ok(messages
                .iter()
                .map(|msg| {
                    json!({
                        "role": match msg.role {
                            crate::models::responses::MessageRole::User => "user",
                            crate::models::responses::MessageRole::Assistant => "assistant",
                            crate::models::responses::MessageRole::Developer => "system",
                            crate::models::responses::MessageRole::System => "system",
                        },
                        "content": msg.content
                    })
                })
                .collect()),
        }
    }

    /// Send the API request
    pub(crate) async fn send_request(&self, payload: &Value) -> Result<Value> {
        self.http_client
            .post(endpoints::CHAT_COMPLETIONS, payload)
            .await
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
