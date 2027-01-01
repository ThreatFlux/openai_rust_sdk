//! Main StreamingApi client for OpenAI streaming operations

use crate::api::base::HttpClient;
use crate::api::common::ApiClientConstructors;
use crate::api::functions::FunctionConfig;
use crate::api::functions::parsing::{needs_responses, tools as with_strict_mode};
use crate::api::legacy_responses::to_modern_request;
use crate::api::responses::ResponsesApi;
use crate::api::responses_v2::ResponsesApiV2;
use crate::api::sse::events;
use crate::constants::endpoints;
use crate::error::{ApiErrorResponse, OpenAIError, Result};
use crate::models::functions::{Tool, ToolChoice};
use crate::models::responses::{Message, ResponseRequest};
use futures::StreamExt as FuturesStreamExt;
use tokio::sync::mpsc;
use tokio_stream::wrappers::UnboundedReceiverStream;

use super::helpers::{collect_stream_response, process_stream_event};
use super::processor::FunctionStreamProcessor;
use super::types::{FunctionStream, ResponseStream};

/// Streaming API client (extends `ResponsesApi`)
#[derive(Clone)]
pub struct StreamingApi {
    /// Underlying responses API client
    responses_api: ResponsesApi,
}

impl StreamingApi {
    /// Create a new `StreamingApi` client
    pub fn new(api_key: impl Into<String>) -> Result<Self> {
        let responses_api = ResponsesApi::new(api_key)?;
        Ok(Self { responses_api })
    }

    /// Create a new `StreamingApi` client with custom base URL
    pub fn with_base_url<S: Into<String>>(api_key: S, base_url: S) -> Result<Self> {
        let responses_api = ResponsesApi::with_base_url(api_key, base_url)?;
        Ok(Self { responses_api })
    }

    /// Create a streaming response
    pub async fn create_response_stream(
        &self,
        request: &ResponseRequest,
    ) -> Result<ResponseStream> {
        // Create a streaming version of the request
        let mut streaming_request = request.clone();
        streaming_request.stream = Some(true);

        // Convert to OpenAI format and send request
        let mut openai_request = self.responses_api.to_openai_format(&streaming_request)?;
        openai_request["stream"] = serde_json::json!(true);

        let response = self
            .responses_api
            .http_client()
            .post_stream(endpoints::CHAT_COMPLETIONS, &openai_request)
            .await?;

        // Convert the response to a stream with event processing
        let stream =
            events(response)?.filter_map(|event| std::future::ready(process_stream_event(event)));

        Ok(Box::pin(stream))
    }

    /// Create a simple text streaming response
    pub async fn create_text_stream(
        &self,
        model: impl Into<String>,
        prompt: impl Into<String>,
    ) -> Result<ResponseStream> {
        let request = ResponseRequest::new_text(model, prompt).with_streaming(true);
        self.create_response_stream(&request).await
    }

    /// Create a streaming chat response
    pub async fn create_chat_stream(
        &self,
        model: impl Into<String>,
        messages: Vec<Message>,
    ) -> Result<ResponseStream> {
        let request = ResponseRequest::new_messages(model, messages).with_streaming(true);
        self.create_response_stream(&request).await
    }

    /// Create a streaming response with instructions
    pub async fn create_instructed_stream(
        &self,
        model: impl Into<String>,
        input: impl Into<String>,
        instructions: impl Into<String>,
    ) -> Result<ResponseStream> {
        let request = ResponseRequest::new_text(model, input)
            .with_instructions(instructions)
            .with_streaming(true);
        self.create_response_stream(&request).await
    }

    /// Collect all chunks from a stream into a single response
    pub async fn collect_stream_response(stream: ResponseStream) -> Result<String> {
        collect_stream_response(stream).await
    }

    /// Create a channel-based stream for easier handling
    pub async fn create_channel_stream(
        &self,
        request: &ResponseRequest,
    ) -> Result<UnboundedReceiverStream<Result<crate::models::responses::StreamChunk>>> {
        let (tx, rx) = mpsc::unbounded_channel();
        let mut stream = self.create_response_stream(request).await?;

        tokio::spawn(async move {
            while let Some(chunk_result) = FuturesStreamExt::next(&mut stream).await {
                if tx.send(chunk_result).is_err() {
                    break; // Receiver dropped
                }
            }
        });

        Ok(UnboundedReceiverStream::new(rx))
    }

    /// Create a streaming response with function calling support.
    ///
    /// As in [`FunctionsApi`](crate::api::functions::FunctionsApi), the GPT-6 family, GPT-5.4 and
    /// later, and models without Chat Completions, such as `o3-pro` and `gpt-5.3-codex`, call
    /// functions through `/v1/responses`, and other models through Chat Completions. To answer the calls of a stored response, send its ID, which `Completed`
    /// holds, as `previous_response_id` with
    /// [`ResponsesApiV2`].
    pub async fn create_function_stream(
        &self,
        request: &ResponseRequest,
        tools: Vec<Tool>,
        tool_choice: Option<ToolChoice>,
    ) -> Result<FunctionStream> {
        let mut request = request.clone();
        request.tools = Some(tools);
        request.tool_choice = tool_choice.or(request.tool_choice);
        if !needs_responses(&request.model) {
            let stream = self.create_response_stream(&request).await?;
            return Ok(FunctionStreamProcessor::into_function_stream(stream));
        }

        let mut modern = to_modern_request(&request);
        modern.tools = with_strict_mode(&request, &FunctionConfig::default(), Some(false));
        let api = ResponsesApiV2::from_http_client(self.responses_api.http_client().clone());
        let events = api.stream_response(&modern).await?;
        Ok(FunctionStreamProcessor::from_responses_events(events))
    }

    /// Create a simple function call stream
    pub async fn call_function_stream(
        &self,
        model: impl Into<String>,
        prompt: impl Into<String>,
        tools: Vec<Tool>,
        tool_choice: Option<ToolChoice>,
    ) -> Result<FunctionStream> {
        let request = ResponseRequest::new_text(model, prompt);
        self.create_function_stream(&request, tools, tool_choice)
            .await
    }

    /// Get access to the underlying `ResponsesApi`
    #[must_use]
    pub fn responses_api(&self) -> &ResponsesApi {
        &self.responses_api
    }
}

impl ApiClientConstructors for StreamingApi {
    fn from_http_client(http_client: HttpClient) -> Self {
        let responses_api = ResponsesApi::from_http_client(http_client);
        Self { responses_api }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_streaming_api_creation() {
        let api = StreamingApi::new("test-key").unwrap();
        assert_eq!(api.responses_api().http_client().api_key(), "test-key");
    }

    #[tokio::test]
    async fn test_stream_request_configuration() {
        let request = ResponseRequest::new_text("gpt-4", "Hello").with_streaming(true);
        assert_eq!(request.stream, Some(true));
    }

    #[tokio::test]
    async fn a_stream_may_start_with_a_byte_order_mark() {
        let server = httpmock::MockServer::start_async().await;
        let chunk = r#"{"id":"c","object":"chat.completion.chunk","created":1,"model":"m","choices":[{"index":0,"delta":{"content":"Hello"},"finish_reason":"stop"}]}"#;
        let mock = server
            .mock_async(|when, then| {
                when.method(httpmock::Method::POST);
                then.status(200)
                    .header("Content-Type", "text/event-stream")
                    .body(format!("\u{FEFF}data: {chunk}\n\ndata: [DONE]\n\n"));
            })
            .await;
        let api = StreamingApi::with_base_url("test-key", server.base_url().as_str()).unwrap();
        let stream = api.create_text_stream("m", "Hi").await.unwrap();
        assert_eq!(collect_stream_response(stream).await.unwrap(), "Hello");
        mock.assert_async().await;
    }
}
