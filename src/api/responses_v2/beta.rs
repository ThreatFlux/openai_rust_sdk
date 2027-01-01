//! Client for the multi-agent beta of the Responses API

use super::endpoints::{Endpoints, include_query};
use super::{DeleteResponseAck, ResponseInputItemList, ResponsesEnvelopeStream};
use crate::api::base::HttpClient;
use crate::api::common::{ApiClientConstructors, StandardListParams};
use crate::error::{OpenAIError, Result};
use crate::models::responses_v2::{
    CompactResponseRequest, CompactedResponse, CreateResponseRequest, InputTokenCountResponse,
    ResponseCreateOptions, ResponseInclude, ResponseObject, RetrieveResponseOptions,
};

/// Client for the multi-agent beta of `/v1/responses`.
///
/// It has the same calls as [`ResponsesApiV2`](super::ResponsesApiV2) and sends
/// `?beta=true` with the `responses_multi_agent=v1` header. Requests also take
/// [`multi_agent`](ResponseCreateOptions::multi_agent). Read the additional
/// items with [`ResponseItem::multi_agent_item`] and find out which agent
/// produced an item or event with `agent_name`.
///
/// ```rust,no_run
/// use openai_rust_sdk::api::common::ApiClientConstructors;
/// use openai_rust_sdk::api::responses_v2::BetaResponsesApi;
/// use openai_rust_sdk::models::responses_v2::{
///     CreateResponseRequest, MultiAgentConfig, ResponseCreateOptions,
/// };
///
/// # async fn run() -> openai_rust_sdk::Result<()> {
/// let api = BetaResponsesApi::new("your-api-key")?;
/// let request = CreateResponseRequest::new_text("gpt-6.2-sol", "Compare three crates.");
/// let options = ResponseCreateOptions::new()
///     .with_multi_agent(MultiAgentConfig::enabled().with_max_concurrent_subagents(3));
/// let response = api.create_response(&request, &options).await?;
/// for item in &response.output {
///     println!("{:?}: {}", item.agent_name(), item.item_type);
/// }
/// # Ok(())
/// # }
/// ```
///
/// [`ResponseItem::multi_agent_item`]: crate::models::responses_v2::ResponseItem::multi_agent_item
#[derive(Clone)]
pub struct BetaResponsesApi {
    /// Calls to the beta endpoints
    endpoints: Endpoints,
}

impl ApiClientConstructors for BetaResponsesApi {
    fn from_http_client(http_client: HttpClient) -> Self {
        Self {
            endpoints: Endpoints::beta(http_client),
        }
    }
}

impl BetaResponsesApi {
    /// Create a response
    pub async fn create_response(
        &self,
        request: &CreateResponseRequest,
        options: &ResponseCreateOptions,
    ) -> Result<ResponseObject> {
        let body = options.to_payload(request).map_err(OpenAIError::Json)?;
        self.endpoints.create(&body).await
    }

    /// Create a response and stream its events
    pub async fn stream_response(
        &self,
        request: &CreateResponseRequest,
        options: &ResponseCreateOptions,
    ) -> Result<ResponsesEnvelopeStream> {
        let body = options
            .to_streaming_payload(request)
            .map_err(OpenAIError::Json)?;
        self.endpoints.create_stream(&body).await
    }

    /// Read a stored response
    pub async fn retrieve_response(
        &self,
        response_id: impl AsRef<str>,
        include: &[ResponseInclude],
    ) -> Result<ResponseObject> {
        self.endpoints
            .retrieve(response_id.as_ref(), include_query(include))
            .await
    }

    /// Stream the events of a stored background response, from the start or
    /// after [`starting_after`](RetrieveResponseOptions::starting_after)
    pub async fn resume_response_stream(
        &self,
        response_id: impl AsRef<str>,
        options: &RetrieveResponseOptions,
    ) -> Result<ResponsesEnvelopeStream> {
        self.endpoints
            .retrieve_stream(response_id.as_ref(), options)
            .await
    }

    /// Delete a stored response
    pub async fn delete_response(&self, response_id: impl AsRef<str>) -> Result<DeleteResponseAck> {
        self.endpoints.delete(response_id.as_ref()).await
    }

    /// Cancel a background response
    pub async fn cancel_response(&self, response_id: impl AsRef<str>) -> Result<ResponseObject> {
        self.endpoints.cancel(response_id.as_ref()).await
    }

    /// Compact context
    pub async fn compact_context(
        &self,
        request: &CompactResponseRequest,
    ) -> Result<CompactedResponse> {
        let body = request.to_payload().map_err(OpenAIError::Json)?;
        self.endpoints.post(&["compact"], &body).await
    }

    /// Count the input tokens of a request
    pub async fn count_input_tokens(
        &self,
        request: &CreateResponseRequest,
        options: &ResponseCreateOptions,
    ) -> Result<InputTokenCountResponse> {
        let body = request.to_input_token_payload_with_options(options)?;
        self.endpoints.count(&body).await
    }

    /// List the input items of a stored response
    pub async fn list_response_input_items(
        &self,
        response_id: impl AsRef<str>,
        params: &StandardListParams,
        include: &[ResponseInclude],
    ) -> Result<ResponseInputItemList> {
        self.endpoints
            .input_items(response_id.as_ref(), params, include)
            .await
    }
}
