use crate::api::base::HttpClient;
use crate::api::common::ApiClientConstructors;
use crate::api::functions::extraction::parse_tool_calls;
use crate::api::functions::tools::{chat_tool, chat_tool_choice};
use crate::api::legacy_responses::{reject_streaming, supported_effort};
use crate::api::shared_utilities::EnumConverter;
use crate::error::{OpenAIError, Result};
use crate::models::gpt5::is_reasoning_model;
use crate::models::responses::{
    Message, MessageRole, ResponseInput, ResponseRequest, ResponseResult,
};
use crate::models::responses_v2::decimal;
use serde::Deserialize;

/// `OpenAI` Responses API client
#[derive(Clone)]
pub struct ResponsesApi {
    /// HTTP client for making API requests
    http_client: HttpClient,
}

impl ApiClientConstructors for ResponsesApi {
    fn from_http_client(http_client: HttpClient) -> Self {
        Self { http_client }
    }
}

impl ResponsesApi {
    /// Create a new `ResponsesApi` client with custom base URL
    pub fn with_base_url<S: Into<String>>(api_key: S, base_url: S) -> Result<Self> {
        Ok(Self {
            http_client: HttpClient::new_with_base_url(api_key, base_url)?,
        })
    }

    /// Create a response using the /v1/chat/completions endpoint
    ///
    /// GPT-5.4 and later, and GPT-6, take tools only without reasoning here, or not at all.
    /// `OpenAIClient::create_response` sends them to `/v1/responses`.
    ///
    /// # Errors
    ///
    /// Besides failed requests, `stream: true` and the settings that
    /// [`to_openai_format`](Self::to_openai_format) refuses are errors.
    pub async fn create_response(&self, request: &ResponseRequest) -> Result<ResponseResult> {
        reject_streaming(request, "StreamingApi::create_response_stream")?;
        let openai_request = self.to_openai_format(request)?;

        let reply: serde_json::Value = self
            .http_client
            .post("/v1/chat/completions", &openai_request)
            .await?;
        let mut result = ResponseResult::deserialize(&reply)?;
        for (index, choice) in result.choices.iter_mut().enumerate() {
            let calls = reply["choices"][index]["message"]["tool_calls"].as_array();
            if let Some(calls) = calls.filter(|calls| !calls.is_empty()) {
                choice.message.function_calls = Some(parse_tool_calls(calls)?);
            }
        }

        // Post-process response for structured outputs
        if let Some(response_format) = &request.response_format {
            self.process_structured_response(&mut result, response_format)?;
        }

        Ok(result)
    }

    /// Convert our internal request format to `OpenAI`'s chat completions format
    ///
    /// # Errors
    ///
    /// Settings that only the Responses API has, such as `previous_response_id` and
    /// `enhanced_tools`, are errors, since the answer would silently ignore them.
    pub fn to_openai_format(&self, request: &ResponseRequest) -> Result<serde_json::Value> {
        use serde_json::json;

        reject_responses_settings(request)?;
        let mut messages = self.convert_input_to_messages(&request.input);
        if let Some(instructions) = &request.instructions {
            messages.insert(0, json!({"role": "system", "content": instructions}));
        }

        let mut openai_request = json!({
            "model": request.model,
            "messages": messages
        });

        self.add_optional_parameters(&mut openai_request, request);
        self.add_response_format(&mut openai_request, request.response_format.as_ref());
        self.add_tools(&mut openai_request, request)?;

        Ok(openai_request)
    }

    /// Convert input to messages format
    fn convert_input_to_messages(&self, input: &ResponseInput) -> Vec<serde_json::Value> {
        match input {
            ResponseInput::Text(text) => {
                vec![serde_json::json!({"role": "user", "content": text})]
            }
            ResponseInput::Messages(msgs) => self.convert_messages_to_openai_format(msgs),
        }
    }

    /// Add tools and tool choice to request
    fn add_tools(
        &self,
        openai_request: &mut serde_json::Value,
        request: &ResponseRequest,
    ) -> Result<()> {
        use serde_json::json;

        let tools = request.tools.as_deref().unwrap_or_default();
        if !tools.is_empty() {
            let tools = tools.iter().map(chat_tool).collect::<Result<Vec<_>>>()?;
            openai_request["tools"] = json!(tools);
        }
        if let Some(choice) = &request.tool_choice {
            openai_request["tool_choice"] = chat_tool_choice(choice, tools);
        }
        if let Some(parallel) = request.parallel_tool_calls {
            openai_request["parallel_tool_calls"] = json!(parallel);
        }
        Ok(())
    }

    /// Convert messages to OpenAI format
    fn convert_messages_to_openai_format(&self, messages: &[Message]) -> Vec<serde_json::Value> {
        use serde_json::json;

        messages
            .iter()
            .map(|msg| {
                let role = self.convert_message_role(&msg.role);
                let content = self.convert_message_content(&msg.content);

                json!({
                    "role": role,
                    "content": content
                })
            })
            .collect()
    }

    /// Convert message role to string using efficient lookup
    fn convert_message_role(&self, role: &MessageRole) -> &'static str {
        EnumConverter::message_role_to_string(role)
    }

    /// Convert message content to JSON value
    fn convert_message_content(
        &self,
        content: &crate::models::responses::MessageContentInput,
    ) -> serde_json::Value {
        use serde_json::json;

        match content {
            crate::models::responses::MessageContentInput::Text(text) => json!(text),
            crate::models::responses::MessageContentInput::Array(contents) => {
                json!(
                    contents
                        .iter()
                        .map(|c| self.convert_message_content_item(c))
                        .collect::<Vec<_>>()
                )
            }
        }
    }

    /// Convert message content item to JSON value
    fn convert_message_content_item(
        &self,
        content: &crate::models::responses::MessageContent,
    ) -> serde_json::Value {
        use serde_json::json;

        match content {
            crate::models::responses::MessageContent::Text { text } => json!({
                "type": "text",
                "text": text
            }),
            crate::models::responses::MessageContent::Image { image_url } => {
                self.convert_image_content(image_url)
            }
        }
    }

    /// Convert image content to JSON value
    fn convert_image_content(
        &self,
        image_url: &crate::models::responses::ImageUrl,
    ) -> serde_json::Value {
        use serde_json::json;

        let mut img = json!({
            "type": "image_url",
            "image_url": {
                "url": image_url.url
            }
        });

        if let Some(detail) = &image_url.detail {
            img["image_url"]["detail"] = json!(self.convert_image_detail(detail));
        }

        img
    }

    /// Convert image detail to string
    fn convert_image_detail(&self, detail: &crate::models::responses::ImageDetail) -> &'static str {
        EnumConverter::image_detail_to_string(detail)
    }

    /// Add optional parameters to request
    fn add_optional_parameters(
        &self,
        openai_request: &mut serde_json::Value,
        request: &ResponseRequest,
    ) {
        use serde_json::json;

        if let Some(temp) = request.temperature {
            openai_request["temperature"] = decimal(temp);
        }
        if let Some(max_tokens) = request.max_tokens {
            // Reasoning models reject the deprecated `max_tokens`.
            let field = if is_reasoning_model(&request.model) {
                "max_completion_tokens"
            } else {
                "max_tokens"
            };
            openai_request[field] = json!(max_tokens);
        }
        if let Some(top_p) = request.top_p {
            openai_request["top_p"] = decimal(top_p);
        }
        if let Some(freq_penalty) = request.frequency_penalty {
            openai_request["frequency_penalty"] = decimal(freq_penalty);
        }
        if let Some(pres_penalty) = request.presence_penalty {
            openai_request["presence_penalty"] = decimal(pres_penalty);
        }
        if request.stream == Some(true) {
            openai_request["stream"] = json!(true);
        }
        if is_reasoning_model(&request.model)
            && let Some(effort) = request.reasoning.as_ref().and_then(|config| config.effort)
        {
            openai_request["reasoning_effort"] = json!(supported_effort(&request.model, effort));
        }
        if let Some(verbosity) = request.text.as_ref().and_then(|text| text.verbosity) {
            openai_request["verbosity"] = json!(verbosity);
        }
        if let Some(key) = &request.prompt_cache_key {
            openai_request["prompt_cache_key"] = json!(key);
        }
    }

    /// Add response format to request
    fn add_response_format(
        &self,
        openai_request: &mut serde_json::Value,
        response_format: Option<&crate::models::responses::ResponseFormat>,
    ) {
        use serde_json::json;

        if let Some(response_format) = response_format {
            match response_format {
                crate::models::responses::ResponseFormat::Text => {}
                crate::models::responses::ResponseFormat::JsonObject => {
                    openai_request["response_format"] = json!({
                        "type": "json_object"
                    });
                }
                crate::models::responses::ResponseFormat::JsonSchema {
                    json_schema,
                    strict,
                } => {
                    let mut format = json!({
                        "name": json_schema.name,
                        "schema": json_schema.schema,
                        "strict": json_schema.strict || *strict
                    });
                    if let Some(description) = &json_schema.description {
                        format["description"] = json!(description);
                    }
                    openai_request["response_format"] =
                        json!({"type": "json_schema", "json_schema": format});
                }
            }
        }
    }

    /// Create a simple text response
    pub async fn create_text_response(
        &self,
        model: impl Into<String>,
        prompt: impl Into<String>,
    ) -> Result<String> {
        let request = ResponseRequest::new_text(model, prompt);
        let response = self.create_response(&request).await?;

        if let Some(choice) = response.choices.first() {
            Ok(choice.message.content.clone().unwrap_or_default())
        } else {
            Err(OpenAIError::invalid_request(
                "No choices returned in response",
            ))
        }
    }

    /// Create a response with instructions
    pub async fn create_instructed_response(
        &self,
        model: impl Into<String>,
        input: impl Into<String>,
        instructions: impl Into<String>,
    ) -> Result<String> {
        let request = ResponseRequest::new_text(model, input).with_instructions(instructions);
        let response = self.create_response(&request).await?;

        if let Some(choice) = response.choices.first() {
            Ok(choice.message.content.clone().unwrap_or_default())
        } else {
            Err(OpenAIError::invalid_request(
                "No choices returned in response",
            ))
        }
    }

    /// Create a response from messages
    pub async fn create_chat_response(
        &self,
        model: impl Into<String>,
        messages: Vec<Message>,
    ) -> Result<String> {
        let request = ResponseRequest::new_messages(model, messages);
        let response = self.create_response(&request).await?;

        if let Some(choice) = response.choices.first() {
            Ok(choice.message.content.clone().unwrap_or_default())
        } else {
            Err(OpenAIError::invalid_request(
                "No choices returned in response",
            ))
        }
    }

    /// Create a response with custom parameters
    pub async fn create_custom_response(
        &self,
        model: impl Into<String>,
        input: ResponseInput,
        temperature: Option<f32>,
        max_tokens: Option<u32>,
        instructions: Option<String>,
    ) -> Result<ResponseResult> {
        let mut request = match input {
            ResponseInput::Text(text) => ResponseRequest::new_text(model, text),
            ResponseInput::Messages(messages) => ResponseRequest::new_messages(model, messages),
        };

        if let Some(temp) = temperature {
            request = request.with_temperature(temp);
        }
        if let Some(tokens) = max_tokens {
            request = request.with_max_tokens(tokens);
        }
        if let Some(instr) = instructions {
            request = request.with_instructions(instr);
        }

        self.create_response(&request).await
    }

    /// Get the HTTP client (for internal use)
    pub(crate) const fn http_client(&self) -> &HttpClient {
        &self.http_client
    }

    /// Process structured response based on response format using data-driven approach
    fn process_structured_response(
        &self,
        result: &mut ResponseResult,
        response_format: &crate::models::responses::ResponseFormat,
    ) -> Result<()> {
        use crate::models::responses::ResponseFormat;

        match response_format {
            ResponseFormat::JsonObject => {
                self.apply_json_processor(result, Self::create_json_validation)
            }
            ResponseFormat::JsonSchema { json_schema, .. } => {
                self.process_with_schema(result, json_schema)
            }
            ResponseFormat::Text => Ok(()),
        }
    }

    /// Apply JSON processor to all choices in result
    fn apply_json_processor<F>(&self, result: &mut ResponseResult, validator: F) -> Result<()>
    where
        F: Fn(&str) -> crate::models::responses::SchemaValidationResult,
    {
        for choice in &mut result.choices {
            if let Some(content) = &choice.message.content {
                let validation = validator(content);
                if let Some(data) = &validation.data {
                    choice.message.structured_data = Some(data.clone());
                }
                choice.message.schema_validation = Some(validation);
            }
        }
        Ok(())
    }

    /// Create JSON object validation result
    fn create_json_validation(content: &str) -> crate::models::responses::SchemaValidationResult {
        use crate::models::responses::SchemaValidationResult;

        match serde_json::from_str::<serde_json::Value>(content) {
            Ok(json_value) => {
                let is_object = json_value.is_object();
                SchemaValidationResult {
                    is_valid: is_object,
                    errors: if is_object {
                        vec![]
                    } else {
                        vec!["Response is not a JSON object".to_string()]
                    },
                    data: Some(json_value),
                }
            }
            Err(e) => SchemaValidationResult {
                is_valid: false,
                errors: vec![format!("Invalid JSON: {}", e)],
                data: None,
            },
        }
    }

    /// Process with schema validation
    fn process_with_schema(
        &self,
        result: &mut ResponseResult,
        json_schema: &crate::models::responses::JsonSchemaSpec,
    ) -> Result<()> {
        self.apply_json_processor(result, |content| {
            Self::create_schema_validation(content, json_schema)
        })
    }

    /// Create schema validation result
    fn create_schema_validation(
        content: &str,
        json_schema: &crate::models::responses::JsonSchemaSpec,
    ) -> crate::models::responses::SchemaValidationResult {
        use crate::models::responses::SchemaValidationResult;

        match serde_json::from_str::<serde_json::Value>(content) {
            Ok(json_value) => {
                let mut validation_result = json_schema.validate(&json_value);
                validation_result.data = Some(json_value);
                validation_result
            }
            Err(e) => SchemaValidationResult {
                is_valid: false,
                errors: vec![format!("Invalid JSON: {}", e)],
                data: None,
            },
        }
    }

    /// Create a structured response with schema validation
    pub async fn create_structured_response<T>(&self, request: &ResponseRequest) -> Result<T>
    where
        T: serde::de::DeserializeOwned,
    {
        let result = self.create_response(request).await?;

        if result.structured_data().is_some() && !result.has_valid_structured_data() {
            return Err(OpenAIError::invalid_request(format!(
                "Schema validation failed: {}",
                result.schema_validation_errors().join(", ")
            )));
        }

        if let Some(structured_data) = result.structured_data() {
            serde_json::from_value(structured_data.clone()).map_err(|e| {
                OpenAIError::invalid_request(format!("Failed to parse structured response: {e}"))
            })
        } else if result.has_valid_structured_data() {
            // Try parsing from content if no structured data but validation passed
            let content = result.output_text();
            serde_json::from_str(&content).map_err(|e| {
                OpenAIError::invalid_request(format!("Failed to parse response content: {e}"))
            })
        } else {
            Err(OpenAIError::invalid_request(
                "No valid structured data in response",
            ))
        }
    }

    /// Create a response with JSON object format
    pub async fn create_json_response(
        &self,
        model: impl Into<String>,
        input: crate::models::responses::ResponseInput,
    ) -> Result<serde_json::Value> {
        let request = match input {
            crate::models::responses::ResponseInput::Text(text) => {
                ResponseRequest::new_text(model, text).with_json_mode()
            }
            crate::models::responses::ResponseInput::Messages(messages) => {
                ResponseRequest::new_messages(model, messages).with_json_mode()
            }
        };

        let result = self.create_response(&request).await?;

        if let Some(structured_data) = result.structured_data() {
            Ok(structured_data.clone())
        } else {
            // Fallback: try parsing content as JSON
            let content = result.output_text();
            serde_json::from_str(&content).map_err(|e| {
                OpenAIError::invalid_request(format!("Response is not valid JSON: {e}"))
            })
        }
    }

    /// Create a response with schema validation
    pub async fn create_schema_validated_response(
        &self,
        model: impl Into<String>,
        input: crate::models::responses::ResponseInput,
        schema_name: impl Into<String>,
        schema: serde_json::Value,
    ) -> Result<serde_json::Value> {
        let request = match input {
            crate::models::responses::ResponseInput::Text(text) => {
                ResponseRequest::new_text(model, text).with_json_schema(schema_name, schema)
            }
            crate::models::responses::ResponseInput::Messages(messages) => {
                ResponseRequest::new_messages(model, messages).with_json_schema(schema_name, schema)
            }
        };

        let result = self.create_response(&request).await?;

        if result.has_valid_structured_data() {
            if let Some(structured_data) = result.structured_data() {
                Ok(structured_data.clone())
            } else {
                Err(OpenAIError::invalid_request(
                    "No structured data in validated response",
                ))
            }
        } else {
            let errors = result.schema_validation_errors();
            Err(OpenAIError::invalid_request(format!(
                "Schema validation failed: {}",
                errors.join(", ")
            )))
        }
    }
}

/// Refuse settings that Chat Completions doesn't have
#[allow(deprecated)] // Stored prompts are refused until the field is removed.
fn reject_responses_settings(request: &ResponseRequest) -> Result<()> {
    let tools = request.enhanced_tools.as_ref();
    let format = request.text.as_ref().and_then(|text| text.format.as_ref());
    let settings = [
        (
            request.previous_response_id.is_some(),
            "previous_response_id",
        ),
        (
            tools.is_some_and(|tools| !tools.is_empty()),
            "enhanced_tools",
        ),
        (
            request.enhanced_tool_choice.is_some(),
            "enhanced_tool_choice",
        ),
        (request.prompt.is_some(), "prompt"),
        (format.is_some(), "text.format"),
    ];
    for (is_set, name) in settings {
        if is_set {
            return Err(OpenAIError::invalid_request(format!(
                "Chat Completions has no {name}; use OpenAIClient::create_response or ResponsesApiV2"
            )));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_responses_api_creation() {
        let api = ResponsesApi::new("test-key").unwrap();
        assert_eq!(api.http_client().api_key(), "test-key");
        assert_eq!(api.http_client().base_url(), "https://api.openai.com");
    }

    #[test]
    fn test_responses_api_empty_key() {
        let result = ResponsesApi::new("");
        assert!(result.is_err());
    }

    #[test]
    fn test_request_builders() {
        let request = ResponseRequest::new_text("gpt-4", "Hello world")
            .with_instructions("Be helpful")
            .with_temperature(0.7)
            .with_max_tokens(100);

        assert_eq!(request.model, "gpt-4");
        assert_eq!(request.instructions, Some("Be helpful".to_string()));
        assert_eq!(request.temperature, Some(0.7));
        assert_eq!(request.max_tokens, Some(100));
    }

    #[test]
    fn test_message_builders() {
        let user_msg = Message::user("Hello");
        assert_eq!(user_msg.role, MessageRole::User);
        assert_eq!(user_msg.text_content(), "Hello");

        let assistant_msg = Message::assistant("Hi there");
        assert_eq!(assistant_msg.role, MessageRole::Assistant);
        assert_eq!(assistant_msg.text_content(), "Hi there");

        let developer_msg = Message::developer("System prompt");
        assert_eq!(developer_msg.role, MessageRole::Developer);
        assert_eq!(developer_msg.text_content(), "System prompt");
    }
}
