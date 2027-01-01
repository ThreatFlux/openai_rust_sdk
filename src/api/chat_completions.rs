//! # Stored chat completions
//!
//! Client for chat completions that were created with `store: true`: list them, read
//! them and their input messages, change their metadata and delete them. To create chat
//! completions, use [`ResponsesApi`](crate::api::responses::ResponsesApi) or, for new
//! work, [`ResponsesApiV2`](crate::api::responses_v2::ResponsesApiV2).

use crate::api::base::HttpClient;
use crate::api::common::{ApiClientConstructors, StandardListParams, build_list_query_params};
use crate::api::rest::{Rest, endpoints, metadata_query};
use crate::error::Result;
use crate::models::chat_completions::{StoredChatCompletion, StoredChatMessage};
use crate::models::shapes::{Deleted, Page};
use serde_json::json;
use std::collections::HashMap;

/// Client for stored chat completions
#[derive(Clone)]
pub struct StoredChatCompletionsApi {
    /// Sends the requests
    rest: Rest,
}

impl ApiClientConstructors for StoredChatCompletionsApi {
    fn from_http_client(http_client: HttpClient) -> Self {
        Self {
            rest: Rest::new(http_client, None),
        }
    }
}

/// Settings for listing stored chat completions
#[derive(Debug, Clone, Default)]
#[non_exhaustive]
pub struct ListStoredChatCompletionsParams {
    /// Pagination and order. The API doesn't take `before`.
    pub page: StandardListParams,
    /// Only completions of this model
    pub model: Option<String>,
    /// Only completions with all of these metadata pairs
    pub metadata: HashMap<String, String>,
}

impl ListStoredChatCompletionsParams {
    /// List all stored completions with these pagination settings
    #[must_use]
    pub fn new(page: StandardListParams) -> Self {
        Self {
            page,
            ..Self::default()
        }
    }

    /// Only list completions of this model
    #[must_use]
    pub fn with_model(mut self, model: impl Into<String>) -> Self {
        self.model = Some(model.into());
        self
    }

    /// Only list completions with this metadata pair. Pairs add up.
    #[must_use]
    pub fn with_metadata(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.metadata.insert(key.into(), value.into());
        self
    }
}

impl StoredChatCompletionsApi {
    /// List stored chat completions
    pub async fn list(
        &self,
        params: &ListStoredChatCompletionsParams,
    ) -> Result<Page<StoredChatCompletion>> {
        let mut query = build_list_query_params(&params.page);
        if let Some(model) = &params.model {
            query.push(("model".to_string(), model.clone()));
        }
        metadata_query(&mut query, &params.metadata);
        self.rest.get(&["chat", "completions"], query).await
    }

    /// Replace the metadata of a stored chat completion
    pub async fn update_metadata(
        &self,
        completion_id: &str,
        metadata: &HashMap<String, String>,
    ) -> Result<StoredChatCompletion> {
        self.rest
            .post(
                &["chat", "completions", completion_id],
                &json!({ "metadata": metadata }),
            )
            .await
    }
}

endpoints! { StoredChatCompletionsApi {
    /// Retrieve a stored chat completion
    get retrieve(completion_id) -> StoredChatCompletion = ["chat", "completions", completion_id];
    /// Delete a stored chat completion
    delete delete(completion_id) -> Deleted = ["chat", "completions", completion_id];
    /// List the input messages of a stored chat completion
    list list_messages(completion_id) -> Page<StoredChatMessage> =
        ["chat", "completions", completion_id, "messages"];
} }
