//! # Conversations API
//!
//! Client for the OpenAI Conversations API, which manages conversations
//! and their items: messages, reasoning, tool calls and their outputs.
//!
//! ```rust,no_run
//! use openai_rust_sdk::ConversationsApi;
//! use openai_rust_sdk::api::common::ApiClientConstructors;
//! use openai_rust_sdk::models::conversations::{
//!     ConversationInputItem, CreateConversationWithItemsRequest,
//! };
//!
//! # async fn run() -> openai_rust_sdk::Result<()> {
//! let api = ConversationsApi::new("your-api-key")?;
//! let first = vec![ConversationInputItem::message("user", "Hello!")];
//! let conversation = api
//!     .create_conversation_with_items(&CreateConversationWithItemsRequest::new(first))
//!     .await?;
//! let more = [ConversationInputItem::message("user", "How are you?")];
//! let added = api
//!     .create_conversation_items(&conversation.id, &more, &[])
//!     .await?;
//! assert_eq!(added.data.len(), 1);
//! # Ok(())
//! # }
//! ```

use crate::api::base::HttpClient;
use crate::api::common::ApiClientConstructors;
use crate::api::rest::{Query, path};
use crate::error::{OpenAIError, Result};
use crate::models::conversations::{
    Conversation, ConversationDeleteResponse, ConversationInclude, ConversationInputItem,
    ConversationItem, ConversationItemList, CreateConversationItemRequest,
    CreateConversationRequest, CreateConversationWithItemsRequest, ListConversationItemsParams,
    UpdateConversationRequest,
};
use reqwest::Method;
use serde_json::json;

/// Conversations API client for managing conversations and items
pub struct ConversationsApi {
    /// Shared HTTP client for making requests
    client: HttpClient,
}

impl ApiClientConstructors for ConversationsApi {
    fn from_http_client(http_client: HttpClient) -> Self {
        Self {
            client: http_client,
        }
    }
}

/// Write `include` values as query parameters
fn include_query(include: &[ConversationInclude]) -> Query {
    include
        .iter()
        .map(|value| ("include".to_string(), value.as_str().to_string()))
        .collect()
}

impl ConversationsApi {
    /// Create a new conversation
    pub async fn create_conversation(
        &self,
        request: &CreateConversationRequest,
    ) -> Result<Conversation> {
        self.client.post("/v1/conversations", request).await
    }

    /// Create a conversation that starts with up to 20 items
    pub async fn create_conversation_with_items(
        &self,
        request: &CreateConversationWithItemsRequest,
    ) -> Result<Conversation> {
        self.client.post("/v1/conversations", request).await
    }

    /// Retrieve a conversation by ID
    pub async fn retrieve_conversation(
        &self,
        conversation_id: impl AsRef<str>,
    ) -> Result<Conversation> {
        let path = path(&["conversations", conversation_id.as_ref()])?;
        self.client.get(&path).await
    }

    /// Update a conversation by ID
    pub async fn update_conversation(
        &self,
        conversation_id: impl AsRef<str>,
        request: &UpdateConversationRequest,
    ) -> Result<Conversation> {
        let path = path(&["conversations", conversation_id.as_ref()])?;
        self.client.post(&path, request).await
    }

    /// Delete a conversation by ID
    pub async fn delete_conversation(
        &self,
        conversation_id: impl AsRef<str>,
    ) -> Result<ConversationDeleteResponse> {
        let path = path(&["conversations", conversation_id.as_ref()])?;
        self.client.delete(&path).await
    }

    /// Add up to 20 items to a conversation and return them as stored
    pub async fn create_conversation_items(
        &self,
        conversation_id: impl AsRef<str>,
        items: &[ConversationInputItem],
        include: &[ConversationInclude],
    ) -> Result<ConversationItemList> {
        let path = path(&["conversations", conversation_id.as_ref(), "items"])?;
        let request = self
            .client
            .request(Method::POST, path)
            .query(include_query(include))
            .json(&json!({ "items": items }))?;
        Ok(request.send().await?.data)
    }

    /// Add one item to a conversation.
    ///
    /// [`Self::create_conversation_items`] adds several at once and takes every item type.
    pub async fn create_conversation_item(
        &self,
        conversation_id: impl AsRef<str>,
        request: &CreateConversationItemRequest,
    ) -> Result<ConversationItem> {
        let item =
            ConversationInputItem::Raw(serde_json::to_value(request).map_err(OpenAIError::Json)?);
        self.create_conversation_items(conversation_id, &[item], &[])
            .await?
            .data
            .into_iter()
            .next()
            .ok_or_else(|| OpenAIError::ParseError("The API returned no created item".to_string()))
    }

    /// Retrieve a specific item from a conversation
    pub async fn retrieve_conversation_item(
        &self,
        conversation_id: impl AsRef<str>,
        item_id: impl AsRef<str>,
    ) -> Result<ConversationItem> {
        self.retrieve_conversation_item_with(conversation_id, item_id, &[])
            .await
    }

    /// Retrieve a specific item with extra data
    pub async fn retrieve_conversation_item_with(
        &self,
        conversation_id: impl AsRef<str>,
        item_id: impl AsRef<str>,
        include: &[ConversationInclude],
    ) -> Result<ConversationItem> {
        let path = path(&[
            "conversations",
            conversation_id.as_ref(),
            "items",
            item_id.as_ref(),
        ])?;
        self.client
            .get_with_query(&path, &include_query(include))
            .await
    }

    /// Delete a specific item from a conversation and return the conversation
    pub async fn delete_conversation_item(
        &self,
        conversation_id: impl AsRef<str>,
        item_id: impl AsRef<str>,
    ) -> Result<Conversation> {
        let path = path(&[
            "conversations",
            conversation_id.as_ref(),
            "items",
            item_id.as_ref(),
        ])?;
        self.client.delete(&path).await
    }

    /// List items in a conversation with optional pagination
    pub async fn list_conversation_items(
        &self,
        conversation_id: impl AsRef<str>,
        params: Option<&ListConversationItemsParams>,
    ) -> Result<ConversationItemList> {
        let path = path(&["conversations", conversation_id.as_ref(), "items"])?;
        let mut query = Vec::new();
        if let Some(params) = params {
            let limit = params.limit.map(|limit| limit.to_string());
            for (name, value) in [
                ("limit", limit.as_ref()),
                ("order", params.order.as_ref()),
                ("after", params.after.as_ref()),
            ] {
                query.extend(value.map(|value| (name.to_string(), value.clone())));
            }
            query.extend(include_query(&params.include));
        }
        self.client.get_with_query(&path, &query).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn test_conversations_api_creation() {
        let api = ConversationsApi::new("test-key").unwrap();
        assert_eq!(api.client.base_url(), "https://api.openai.com");
    }

    #[test]
    fn test_conversations_api_creation_with_base_url() {
        let api =
            ConversationsApi::new_with_base_url("test-key", "https://custom.api.com").unwrap();
        assert_eq!(api.client.base_url(), "https://custom.api.com");
    }

    #[test]
    fn test_conversations_api_empty_key_fails() {
        let result = ConversationsApi::new("");
        assert!(result.is_err());
    }

    #[test]
    fn test_create_conversation_request_serialization() {
        let mut metadata = HashMap::new();
        metadata.insert("key".to_string(), "value".to_string());
        let req = CreateConversationRequest {
            metadata: Some(metadata),
        };
        let json = serde_json::to_value(&req).unwrap();
        assert_eq!(json["metadata"]["key"], "value");
    }

    #[test]
    fn test_create_conversation_request_empty() {
        let req = CreateConversationRequest { metadata: None };
        let json = serde_json::to_value(&req).unwrap();
        assert!(json.get("metadata").is_none());
    }

    #[test]
    fn test_update_conversation_request_serialization() {
        let req = UpdateConversationRequest { metadata: None };
        let json = serde_json::to_value(&req).unwrap();
        assert!(json.get("metadata").is_none());
    }

    #[test]
    fn test_conversation_deserialization() {
        let json = r#"{
            "id": "conv-123",
            "object": "conversation",
            "created_at": 1700000000,
            "metadata": {"project": "test"}
        }"#;
        let conv: Conversation = serde_json::from_str(json).unwrap();
        assert_eq!(conv.id, "conv-123");
        assert_eq!(conv.object, "conversation");
        let meta = conv.metadata.unwrap();
        assert_eq!(meta.get("project"), Some(&"test".to_string()));
    }

    #[test]
    fn test_conversation_delete_response() {
        let json = r#"{"id": "conv-123", "object": "conversation.deleted", "deleted": true}"#;
        let resp: ConversationDeleteResponse = serde_json::from_str(json).unwrap();
        assert!(resp.deleted);
        assert_eq!(resp.id, "conv-123");
    }

    #[test]
    fn test_conversation_item_deserialization() {
        let json = r#"{
            "id": "item-1",
            "type": "message",
            "role": "user",
            "content": [{"type": "input_text", "text": "Hello"}],
            "status": "completed"
        }"#;
        let item: ConversationItem = serde_json::from_str(json).unwrap();
        assert_eq!(item.id.as_deref(), Some("item-1"));
        assert_eq!(item.text(), "Hello");
        assert_eq!(item.type_field, "message");
        assert_eq!(item.role, Some("user".to_string()));
        assert_eq!(item.status, Some("completed".to_string()));
    }

    #[test]
    fn test_create_conversation_item_request() {
        let req = CreateConversationItemRequest {
            type_field: "message".to_string(),
            role: Some("user".to_string()),
            content: Some(vec![serde_json::json!({"type": "text", "text": "Hi"})]),
        };
        let json = serde_json::to_value(&req).unwrap();
        assert_eq!(json["type"], "message");
        assert_eq!(json["role"], "user");
    }

    #[test]
    fn test_conversation_item_list_deserialization() {
        let json = r#"{"object": "list", "data": [], "has_more": false}"#;
        let list: ConversationItemList = serde_json::from_str(json).unwrap();
        assert!(list.data.is_empty());
        assert!(!list.has_more);
    }

    #[test]
    fn test_list_conversation_items_params() {
        let params = ListConversationItemsParams {
            limit: Some(10),
            order: Some("asc".to_string()),
            after: Some("item-0".to_string()),
            include: Vec::new(),
        };
        let json = serde_json::to_value(&params).unwrap();
        assert_eq!(json["limit"], 10);
        assert_eq!(json["order"], "asc");
        assert!(json.get("include").is_none());
    }
}
