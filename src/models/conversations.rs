//! # Conversations API Models
//!
//! Data structures for the OpenAI Conversations API, which manages
//! conversations and their items.
//!
//! ## Endpoints
//!
//! - `POST /v1/conversations` - Create a conversation
//! - `GET /v1/conversations/{id}` - Retrieve a conversation
//! - `POST /v1/conversations/{id}` - Update a conversation
//! - `DELETE /v1/conversations/{id}` - Delete a conversation
//! - `POST /v1/conversations/{id}/items` - Create items
//! - `GET /v1/conversations/{id}/items/{item_id}` - Retrieve an item
//! - `DELETE /v1/conversations/{id}/items/{item_id}` - Delete an item
//! - `GET /v1/conversations/{id}/items` - List items

use crate::models::shapes::{Unmodeled, setters, string_enum, text_or_list};
use crate::{De, Ser};
use serde::{self, Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::HashMap;

/// A conversation object returned by the Conversations API.
#[derive(Debug, Clone, Ser, De)]
pub struct Conversation {
    /// The unique identifier for the conversation.
    pub id: String,

    /// The object type, always "conversation".
    pub object: String,

    /// Unix timestamp (in seconds) of when the conversation was created.
    pub created_at: u64,

    /// Optional metadata associated with the conversation.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metadata: Option<HashMap<String, String>>,
}

/// Request body for creating a new conversation.
#[derive(Debug, Clone, Default, Ser, De)]
pub struct CreateConversationRequest {
    /// Optional metadata to attach to the conversation.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metadata: Option<HashMap<String, String>>,
}

/// Request body for creating a conversation that starts with items.
#[derive(Debug, Clone, Default, Ser, De)]
#[non_exhaustive]
pub struct CreateConversationWithItemsRequest {
    /// Up to 20 items to start the conversation with.
    pub items: Vec<ConversationInputItem>,

    /// Optional metadata to attach to the conversation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metadata: Option<HashMap<String, String>>,

    /// Your own opaque identifier of the end user.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub safety_identifier: Option<String>,
}

impl CreateConversationWithItemsRequest {
    /// Start a conversation with these items.
    #[must_use]
    pub fn new(items: Vec<ConversationInputItem>) -> Self {
        Self {
            items,
            ..Self::default()
        }
    }
}

setters! {
    CreateConversationWithItemsRequest {
        with_metadata(metadata: HashMap<String, String>);
        with_safety_identifier(safety_identifier: into String);
    }
}

/// Request body for updating an existing conversation.
#[derive(Debug, Clone, Ser, De)]
pub struct UpdateConversationRequest {
    /// Optional metadata to update on the conversation.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metadata: Option<HashMap<String, String>>,
}

/// Response returned when a conversation is deleted.
#[derive(Debug, Clone, Ser, De)]
pub struct ConversationDeleteResponse {
    /// The ID of the deleted conversation.
    pub id: String,

    /// The object type.
    pub object: String,

    /// Whether the conversation was successfully deleted.
    pub deleted: bool,
}

/// An item within a conversation: a message, a reasoning item, a tool call and so on.
///
/// The fields most item types share are typed. Everything else an item carries, such
/// as `call_id` or `output`, is in [`Self::extra`], so items of any type can be read.
#[derive(Debug, Clone, Ser, De)]
pub struct ConversationItem {
    /// The unique identifier for the item. Custom tool calls can lack one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,

    /// The type of the item (e.g., "message").
    #[serde(rename = "type")]
    pub type_field: String,

    /// The role of the item author (e.g., "user", "assistant").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,

    /// The content of a message or reasoning item.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content: Option<Vec<Value>>,

    /// The status of the item (e.g., "completed", "in_progress").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,

    /// All other fields of the item, as received.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

impl ConversationItem {
    /// The text of a message, joined from its text parts.
    #[must_use]
    pub fn text(&self) -> String {
        self.content
            .iter()
            .flatten()
            .filter_map(|part| part.get("text")?.as_str())
            .collect()
    }

    /// Turn the item back into JSON, for example to decode it into your own type.
    #[must_use]
    pub fn into_value(self) -> Value {
        serde_json::to_value(self).unwrap_or_default()
    }
}

text_or_list! {
    /// Content of a message: plain text, or content parts as JSON
    pub enum ConversationContent {
        /// Content parts, such as `{"type": "input_text", "text": "..."}`
        Parts(Value),
    }
}

/// An item to add to a conversation.
#[derive(Debug, Clone, Ser, De)]
#[serde(tag = "type", rename_all = "snake_case")]
#[non_exhaustive]
pub enum ConversationInputItem {
    /// A message
    Message {
        /// Author: `user`, `assistant`, `system` or `developer`
        role: String,
        /// Text or content parts
        content: ConversationContent,
    },
    /// A function call the model made
    FunctionCall {
        /// ID that links the call to its output
        call_id: String,
        /// Name of the function
        name: String,
        /// Arguments as a JSON string
        arguments: String,
    },
    /// The output of a function call
    FunctionCallOutput {
        /// ID of the call this answers
        call_id: String,
        /// Text or content parts
        output: ConversationContent,
    },
    /// A reference to an existing item
    ItemReference {
        /// ID of the item
        id: String,
    },
    /// Any other item type, sent as given
    #[serde(untagged)]
    Raw(Value),
}

impl ConversationInputItem {
    /// A message from `role`.
    #[must_use]
    pub fn message(role: impl Into<String>, content: impl Into<ConversationContent>) -> Self {
        Self::Message {
            role: role.into(),
            content: content.into(),
        }
    }
}

impl From<Value> for ConversationInputItem {
    fn from(item: Value) -> Self {
        Self::Raw(item)
    }
}

string_enum! {
    /// Extra data to include in returned items.
    pub enum ConversationInclude {
        /// Results of file search calls
        FileSearchResults = "file_search_call.results",
        /// Results of web search calls
        WebSearchResults = "web_search_call.results",
        /// Sources of web search calls
        WebSearchSources = "web_search_call.action.sources",
        /// Image URLs of input messages
        InputImageUrls = "message.input_image.image_url",
        /// Image URLs of computer call outputs
        ComputerCallImageUrls = "computer_call_output.output.image_url",
        /// Outputs of code interpreter calls
        CodeInterpreterOutputs = "code_interpreter_call.outputs",
        /// Encrypted reasoning content
        EncryptedReasoning = "reasoning.encrypted_content",
        /// Log probabilities of assistant text
        OutputTextLogprobs = "message.output_text.logprobs",
    }
}

/// Request body for creating a new item in a conversation.
#[derive(Debug, Clone, Ser, De)]
pub struct CreateConversationItemRequest {
    /// The type of the item (e.g., "message").
    #[serde(rename = "type")]
    pub type_field: String,

    /// The role of the item author (e.g., "user", "assistant").
    #[serde(skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,

    /// The content of the item.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content: Option<Vec<Value>>,
}

/// A paginated list of conversation items.
#[derive(Debug, Clone, Ser, De)]
pub struct ConversationItemList {
    /// The object type, typically "list".
    pub object: String,

    /// The list of conversation items.
    pub data: Vec<ConversationItem>,

    /// The ID of the first item in the list.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub first_id: Option<String>,

    /// The ID of the last item in the list.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_id: Option<String>,

    /// Whether there are more items available beyond this page.
    pub has_more: bool,
}

/// Query parameters for listing items in a conversation.
#[derive(Debug, Clone, Default, Ser, De)]
pub struct ListConversationItemsParams {
    /// Maximum number of items to return.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,

    /// Sort order ("asc" or "desc", the default).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub order: Option<String>,

    /// Cursor for pagination; returns items after this ID.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,

    /// Extra data to include in the items.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub include: Vec<ConversationInclude>,
}
