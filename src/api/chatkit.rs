//! # ChatKit API (beta)
//!
//! Client for ChatKit sessions, which give a chat frontend a short-lived client
//! secret, and for the threads they create. Requests carry
//! `OpenAI-Beta: chatkit_beta=v1`.

use crate::api::base::HttpClient;
use crate::api::common::{ApiClientConstructors, StandardListParams, build_list_query_params};
use crate::api::rest::{Rest, endpoints};
use crate::error::Result;
use crate::models::chatkit::{
    ChatKitSession, ChatKitThread, ChatKitThreadItem, CreateChatKitSessionRequest,
};
use crate::models::shapes::{Deleted, Page};

/// `OpenAI-Beta` value of the ChatKit API
const CHATKIT_BETA: &str = "chatkit_beta=v1";

/// ChatKit API client
#[derive(Clone)]
pub struct ChatKitApi {
    /// Sends requests with the beta header
    rest: Rest,
}

impl ApiClientConstructors for ChatKitApi {
    fn from_http_client(http_client: HttpClient) -> Self {
        Self {
            rest: Rest::new(http_client, Some(CHATKIT_BETA)),
        }
    }
}

impl ChatKitApi {
    /// List threads, optionally only those of one end user
    pub async fn list_threads(
        &self,
        user: Option<&str>,
        params: &StandardListParams,
    ) -> Result<Page<ChatKitThread>> {
        let mut query = build_list_query_params(params);
        if let Some(user) = user {
            query.push(("user".to_string(), user.to_string()));
        }
        self.rest.get(&["chatkit", "threads"], query).await
    }
}

endpoints! { ChatKitApi {
    /// Create a session for one end user
    post create_session(; CreateChatKitSessionRequest) -> ChatKitSession = ["chatkit", "sessions"];
    /// Cancel a session. Its client secret stops working.
    trigger cancel_session(session_id) -> ChatKitSession =
        ["chatkit", "sessions", session_id, "cancel"];
    /// Retrieve a thread
    get retrieve_thread(thread_id) -> ChatKitThread = ["chatkit", "threads", thread_id];
    /// Delete a thread with its items
    delete delete_thread(thread_id) -> Deleted = ["chatkit", "threads", thread_id];
    /// List the items of a thread
    list list_thread_items(thread_id) -> Page<ChatKitThreadItem> =
        ["chatkit", "threads", thread_id, "items"];
} }
