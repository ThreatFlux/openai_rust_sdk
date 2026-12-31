//! Convenience client for the GPT-5 and GPT-6 model families.
//!
//! Every call goes to `POST /v1/responses`, so reasoning effort, verbosity,
//! tools, tool choice and `previous_response_id` all reach the API.

#![allow(clippy::missing_docs_in_private_items)]

use crate::{
    api::{
        base::HttpClient,
        common::ApiClientConstructors,
        legacy_responses::{reject_streaming, to_modern_request, to_result},
        responses_v2::ResponsesApiV2,
    },
    error::{OpenAIError, Result},
    models::{
        functions::{Tool, ToolChoice},
        gpt5::{ReasoningConfig, ReasoningEffort, TextConfig, Verbosity, models},
        responses::{ResponseInput, ResponseRequest, ResponseResult},
    },
};

/// Convenience client for GPT-5 and GPT-6 models, backed by the Responses API
pub struct GPT5Api {
    /// Underlying Responses API client
    responses_api: ResponsesApiV2,
}

impl ApiClientConstructors for GPT5Api {
    fn from_http_client(http_client: HttpClient) -> Self {
        Self {
            responses_api: ResponsesApiV2::from_http_client(http_client),
        }
    }
}

impl GPT5Api {
    /// Create a new GPT-5 API client
    pub fn new(api_key: String) -> Result<Self> {
        Ok(Self {
            responses_api: ResponsesApiV2::new(api_key)?,
        })
    }

    /// Create a new client with a custom base URL
    pub fn new_with_base_url(api_key: String, base_url: String) -> Result<Self> {
        Ok(Self {
            responses_api: ResponsesApiV2::new_with_base_url(api_key, base_url)?,
        })
    }

    /// Send a request built with [`GPT5RequestBuilder`], or by hand.
    ///
    /// The GPT-6 family does not accept `minimal` reasoning effort. OpenAI's
    /// migration guide replaces it with `low`, and so does this method, for GPT-5.1 and
    /// later too.
    ///
    /// The choice's `finish_reason` is `stop`, `tool_calls`, `length` when the answer was cut
    /// off at the token limit, or `content_filter`. Other reasons of an incomplete response
    /// are passed on as the API names them, or as `incomplete` if this crate doesn't know them.
    /// So is a response that isn't finished yet. Calls of custom tools are listed with the function
    /// calls, with the raw input text as their arguments.
    ///
    /// # Errors
    ///
    /// Besides failed requests, a response that failed or was cancelled is an error with the
    /// API's message. `stream: true` is refused: use [`ResponsesApiV2::stream_response`].
    pub async fn create_response(&self, request: &ResponseRequest) -> Result<ResponseResult> {
        reject_streaming(request, "ResponsesApiV2::stream_response")?;
        let response = self
            .responses_api
            .create_response(&to_modern_request(request))
            .await?;
        to_result(request, &response)
    }

    /// Create a response with minimal reasoning for fastest time-to-first-token
    pub async fn create_minimal_response(
        &self,
        model: &str,
        input: impl Into<ResponseInput>,
    ) -> Result<ResponseResult> {
        let request = ResponseRequest {
            model: model.to_string(),
            input: input.into(),
            reasoning: Some(ReasoningConfig::minimal()),
            text: Some(TextConfig::low()),
            ..Default::default()
        };

        self.create_response(&request).await
    }

    /// Create a response with low latency settings
    pub async fn create_fast_response(
        &self,
        model: &str,
        input: impl Into<ResponseInput>,
        verbosity: Verbosity,
    ) -> Result<ResponseResult> {
        let request = ResponseRequest {
            model: model.to_string(),
            input: input.into(),
            reasoning: Some(ReasoningConfig::low()),
            text: Some(TextConfig::new(verbosity)),
            ..Default::default()
        };

        self.create_response(&request).await
    }

    /// Create a response with configurable reasoning effort
    pub async fn create_reasoned_response(
        &self,
        model: &str,
        input: impl Into<ResponseInput>,
        effort: ReasoningEffort,
        verbosity: Verbosity,
    ) -> Result<ResponseResult> {
        let request = ResponseRequest {
            model: model.to_string(),
            input: input.into(),
            reasoning: Some(ReasoningConfig::new(effort)),
            text: Some(TextConfig::new(verbosity)),
            ..Default::default()
        };

        self.create_response(&request).await
    }

    /// Create a response for complex reasoning tasks
    pub async fn create_complex_response(
        &self,
        input: impl Into<ResponseInput>,
        instructions: Option<String>,
    ) -> Result<ResponseResult> {
        let request = ResponseRequest {
            model: models::GPT_6_2_SOL.to_string(),
            input: input.into(),
            instructions,
            reasoning: Some(ReasoningConfig::high()),
            text: Some(TextConfig::high()),
            ..Default::default()
        };

        self.create_response(&request).await
    }

    /// Create a response for coding tasks with optimal settings
    pub async fn create_coding_response(
        &self,
        input: impl Into<ResponseInput>,
        verbosity: Verbosity,
    ) -> Result<ResponseResult> {
        let request = ResponseRequest {
            model: models::GPT_6_2_SOL.to_string(),
            input: input.into(),
            reasoning: Some(ReasoningConfig::medium()),
            text: Some(TextConfig::new(verbosity)),
            instructions: Some("You are an expert programmer. Generate clean, efficient, and well-documented code.".to_string()),
            ..Default::default()
        };

        self.create_response(&request).await
    }

    /// Create a response for frontend development
    pub async fn create_frontend_response(
        &self,
        input: impl Into<ResponseInput>,
    ) -> Result<ResponseResult> {
        let request = ResponseRequest {
            model: models::GPT_6_2_SOL.to_string(),
            input: input.into(),
            reasoning: Some(ReasoningConfig::medium()),
            text: Some(TextConfig::medium()),
            instructions: Some("You are an expert frontend developer. Generate modern, responsive, and accessible UI code.".to_string()),
            ..Default::default()
        };

        self.create_response(&request).await
    }

    /// Continue a conversation using previous response ID for `CoT`
    pub async fn continue_conversation(
        &self,
        model: &str,
        input: impl Into<ResponseInput>,
        previous_response_id: String,
        effort: ReasoningEffort,
    ) -> Result<ResponseResult> {
        let request = ResponseRequest {
            model: model.to_string(),
            input: input.into(),
            previous_response_id: Some(previous_response_id),
            reasoning: Some(ReasoningConfig::new(effort)),
            ..Default::default()
        };

        self.create_response(&request).await
    }

    /// Create a response with tools and minimal reasoning
    pub async fn create_tool_response(
        &self,
        model: &str,
        input: impl Into<ResponseInput>,
        tools: Vec<Tool>,
        tool_choice: Option<ToolChoice>,
    ) -> Result<ResponseResult> {
        let request = ResponseRequest {
            model: model.to_string(),
            input: input.into(),
            tools: Some(tools),
            tool_choice,
            reasoning: Some(ReasoningConfig::minimal()),
            text: Some(TextConfig::low()),
            ..Default::default()
        };

        self.create_response(&request).await
    }

    /// Create a cost-optimized response using GPT-6.1 Terra
    pub async fn create_cost_optimized_response(
        &self,
        input: impl Into<ResponseInput>,
    ) -> Result<ResponseResult> {
        let request = ResponseRequest {
            model: models::GPT_6_1_TERRA.to_string(),
            input: input.into(),
            reasoning: Some(ReasoningConfig::low()),
            text: Some(TextConfig::medium()),
            ..Default::default()
        };

        self.create_response(&request).await
    }

    /// Create a high-throughput response using GPT-6 Luna
    pub async fn create_high_throughput_response(
        &self,
        input: impl Into<ResponseInput>,
    ) -> Result<ResponseResult> {
        let request = ResponseRequest {
            model: models::GPT_6_LUNA.to_string(),
            input: input.into(),
            reasoning: Some(ReasoningConfig::minimal()),
            text: Some(TextConfig::low()),
            ..Default::default()
        };

        self.create_response(&request).await
    }

    // For streaming, use `ResponsesApiV2::stream_response`.
}

/// Builder for GPT-5 requests with fluent API
#[allow(clippy::missing_docs_in_private_items)]
pub struct GPT5RequestBuilder {
    model: String,
    input: Option<ResponseInput>,
    instructions: Option<String>,
    previous_response_id: Option<String>,
    reasoning_effort: Option<ReasoningEffort>,
    verbosity: Option<Verbosity>,
    tools: Option<Vec<Tool>>,
    tool_choice: Option<ToolChoice>,
    temperature: Option<f32>,
    max_tokens: Option<u32>,
}

impl Default for GPT5RequestBuilder {
    fn default() -> Self {
        Self::new()
    }
}

impl GPT5RequestBuilder {
    /// Create a new GPT-5 request builder
    #[must_use]
    pub fn new() -> Self {
        Self {
            model: models::GPT_6_2_SOL.to_string(),
            input: None,
            instructions: None,
            previous_response_id: None,
            reasoning_effort: None,
            verbosity: None,
            tools: None,
            tool_choice: None,
            temperature: None,
            max_tokens: None,
        }
    }

    /// Set the model
    #[must_use]
    pub fn model(mut self, model: impl Into<String>) -> Self {
        self.model = model.into();
        self
    }

    /// Use GPT-6.2 Sol (default)
    #[must_use]
    pub fn gpt6_sol(self) -> Self {
        self.model(models::GPT_6_2_SOL)
    }

    /// Use GPT-6.1 Terra
    #[must_use]
    pub fn gpt6_terra(self) -> Self {
        self.model(models::GPT_6_1_TERRA)
    }

    /// Use GPT-6 Luna
    #[must_use]
    pub fn gpt6_luna(self) -> Self {
        self.model(models::GPT_6_LUNA)
    }

    /// Use GPT-6.3 Astra
    #[must_use]
    pub fn gpt6_astra(self) -> Self {
        self.model(models::GPT_6_3_ASTRA)
    }

    /// Use GPT-5
    #[must_use]
    #[deprecated(since = "4.0.0", note = "gpt-5 shut down on 2026-12-11; use gpt6_sol")]
    #[allow(deprecated)]
    pub fn gpt5(mut self) -> Self {
        self.model = models::GPT_5.to_string();
        self
    }

    /// Use GPT-5-mini
    #[must_use]
    #[deprecated(
        since = "4.0.0",
        note = "gpt-5-mini shut down on 2026-12-11; use gpt6_terra"
    )]
    #[allow(deprecated)]
    pub fn gpt5_mini(mut self) -> Self {
        self.model = models::GPT_5_MINI.to_string();
        self
    }

    /// Use GPT-5-nano
    #[must_use]
    #[deprecated(
        since = "4.0.0",
        note = "gpt-5-nano shut down on 2026-12-11; use gpt6_luna"
    )]
    #[allow(deprecated)]
    pub fn gpt5_nano(mut self) -> Self {
        self.model = models::GPT_5_NANO.to_string();
        self
    }

    /// Set the input
    #[must_use]
    pub fn input(mut self, input: impl Into<ResponseInput>) -> Self {
        self.input = Some(input.into());
        self
    }

    /// Set instructions
    pub fn instructions(mut self, instructions: impl Into<String>) -> Self {
        self.instructions = Some(instructions.into());
        self
    }

    /// Set previous response ID for conversation continuation
    pub fn previous_response(mut self, id: impl Into<String>) -> Self {
        self.previous_response_id = Some(id.into());
        self
    }

    /// Set reasoning effort
    #[must_use]
    pub fn reasoning(mut self, effort: ReasoningEffort) -> Self {
        self.reasoning_effort = Some(effort);
        self
    }

    /// Use minimal reasoning
    #[must_use]
    pub fn minimal_reasoning(mut self) -> Self {
        self.reasoning_effort = Some(ReasoningEffort::Minimal);
        self
    }

    /// Use low reasoning
    #[must_use]
    pub fn low_reasoning(mut self) -> Self {
        self.reasoning_effort = Some(ReasoningEffort::Low);
        self
    }

    /// Use medium reasoning. Without a choice, the model's own default applies.
    #[must_use]
    pub fn medium_reasoning(mut self) -> Self {
        self.reasoning_effort = Some(ReasoningEffort::Medium);
        self
    }

    /// Use high reasoning
    #[must_use]
    pub fn high_reasoning(mut self) -> Self {
        self.reasoning_effort = Some(ReasoningEffort::High);
        self
    }

    /// Set verbosity
    #[must_use]
    pub fn verbosity(mut self, verbosity: Verbosity) -> Self {
        self.verbosity = Some(verbosity);
        self
    }

    /// Use low verbosity
    #[must_use]
    pub fn low_verbosity(mut self) -> Self {
        self.verbosity = Some(Verbosity::Low);
        self
    }

    /// Use medium verbosity (default)
    #[must_use]
    pub fn medium_verbosity(mut self) -> Self {
        self.verbosity = Some(Verbosity::Medium);
        self
    }

    /// Use high verbosity
    #[must_use]
    pub fn high_verbosity(mut self) -> Self {
        self.verbosity = Some(Verbosity::High);
        self
    }

    /// Add tools
    #[must_use]
    pub fn tools(mut self, tools: Vec<Tool>) -> Self {
        self.tools = Some(tools);
        self
    }

    /// Set tool choice
    #[must_use]
    pub fn tool_choice(mut self, choice: ToolChoice) -> Self {
        self.tool_choice = Some(choice);
        self
    }

    /// Set temperature
    #[must_use]
    pub fn temperature(mut self, temp: f32) -> Self {
        self.temperature = Some(temp);
        self
    }

    /// Set max tokens
    #[must_use]
    pub fn max_tokens(mut self, tokens: u32) -> Self {
        self.max_tokens = Some(tokens);
        self
    }

    /// Build the request
    pub fn build(self) -> Result<ResponseRequest> {
        let input = self
            .input
            .ok_or_else(|| OpenAIError::InvalidRequest("Input is required".to_string()))?;

        Ok(ResponseRequest {
            model: self.model,
            input,
            instructions: self.instructions,
            previous_response_id: self.previous_response_id,
            reasoning: self.reasoning_effort.map(ReasoningConfig::new),
            text: self.verbosity.map(TextConfig::new),
            tools: self.tools,
            tool_choice: self.tool_choice,
            temperature: self.temperature,
            max_tokens: self.max_tokens,
            ..Default::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::functions::FunctionTool;
    use httpmock::prelude::*;
    use serde_json::{Value, json};

    /// A completed response in the documented shape.
    fn reply(output: &Value) -> Value {
        json!({
            "id": "resp_1", "object": "response", "created_at": 1, "status": "completed",
            "model": "gpt-6.2-sol", "output": output,
            "usage": {"input_tokens": 1, "output_tokens": 1, "total_tokens": 2}
        })
    }

    fn client(server: &MockServer) -> GPT5Api {
        GPT5Api::new_with_base_url("test-key".into(), server.base_url()).expect("client")
    }

    #[tokio::test]
    async fn tool_calls_send_tools_reasoning_and_verbosity() {
        let server = MockServer::start_async().await;
        let mock = server
            .mock_async(|when, then| {
                when.method(POST).path("/v1/responses").json_body(json!({
                    "model": "gpt-6.2-sol",
                    "input": "Weather in Paris?",
                    "reasoning": {"effort": "low"},
                    "text": {"verbosity": "low"},
                    "tool_choice": "auto",
                    "tools": [{
                        "type": "function", "name": "get_weather", "description": "Weather",
                        "parameters": {"type": "object"}
                    }]
                }));
                then.status(200).json_body(reply(&json!([{
                    "type": "function_call", "id": "fc_1", "call_id": "call_1",
                    "name": "get_weather", "arguments": "{\"city\":\"Paris\"}",
                    "status": "completed"
                }])));
            })
            .await;

        let tool = Tool::function(FunctionTool {
            name: "get_weather".into(),
            description: "Weather".into(),
            parameters: json!({"type": "object"}),
            strict: None,
        });
        let result = client(&server)
            .create_tool_response(
                models::GPT_6_2_SOL,
                "Weather in Paris?",
                vec![tool],
                Some(ToolChoice::Auto),
            )
            .await
            .expect("response");

        mock.assert_async().await;
        let calls = result.choices[0].message.function_calls.as_ref().unwrap();
        assert_eq!(calls[0].call_id, "call_1");
        assert_eq!(calls[0].name, "get_weather");
    }

    #[tokio::test]
    async fn continued_conversations_send_the_previous_response_id() {
        let server = MockServer::start_async().await;
        let mock = server
            .mock_async(|when, then| {
                when.method(POST).path("/v1/responses").json_body(json!({
                    "model": "gpt-6-luna",
                    "input": "And now?",
                    "previous_response_id": "resp_0",
                    "reasoning": {"effort": "high"}
                }));
                then.status(200).json_body(reply(&json!([{
                    "type": "message", "id": "msg_1", "role": "assistant", "status": "completed",
                    "content": [{"type": "output_text", "text": "Done", "annotations": []}]
                }])));
            })
            .await;

        let result = client(&server)
            .continue_conversation(
                models::GPT_6_LUNA,
                "And now?",
                "resp_0".into(),
                ReasoningEffort::High,
            )
            .await
            .expect("response");

        mock.assert_async().await;
        assert_eq!(result.id.as_deref(), Some("resp_1"));
        assert_eq!(result.choices[0].message.content.as_deref(), Some("Done"));
    }
}
