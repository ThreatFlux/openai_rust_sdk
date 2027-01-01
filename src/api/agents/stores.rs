//! History stores, memory stores and memory notes

use super::{AgentsApi, CursorListParams};
use crate::api::rest::endpoints;
use crate::error::Result;
use crate::models::agents::{
    AgentSession, AgentStore, AgentStoreRequest, CreateMemoryNoteRequest, MemoryNote,
    MemoryNoteMetadata, UpdateMemoryNoteRequest,
};
use crate::models::shapes::{CursorPage, Deleted, Page};
use reqwest::Method;

impl AgentsApi {
    /// List history stores
    pub async fn list_history_stores(
        &self,
        params: &CursorListParams,
    ) -> Result<CursorPage<AgentStore>> {
        self.rest
            .get(&["agents", "history_stores"], params.to_query())
            .await
    }

    /// List the sessions kept in a history store
    pub async fn list_history_store_sessions(
        &self,
        store_id: &str,
        params: &CursorListParams,
    ) -> Result<CursorPage<AgentSession>> {
        self.rest
            .get(
                &["agents", "history_stores", store_id, "sessions"],
                params.to_query(),
            )
            .await
    }

    /// List memory stores
    pub async fn list_memory_stores(
        &self,
        params: &CursorListParams,
    ) -> Result<CursorPage<AgentStore>> {
        self.rest
            .get(&["agents", "memory_stores"], params.to_query())
            .await
    }

    /// Delete a memory note. The call fails if the note has moved on from
    /// `expected_revision`.
    pub async fn delete_memory_note(
        &self,
        store_id: &str,
        note_id: &str,
        expected_revision: u64,
    ) -> Result<Deleted> {
        let segments = ["agents", "memory_stores", store_id, "notes", note_id];
        let request = self.rest.request(Method::DELETE, &segments)?.query([(
            "expected_revision".to_string(),
            expected_revision.to_string(),
        )]);
        Ok(request.send().await?.data)
    }
}

endpoints! { AgentsApi {
    /// Create a history store
    post create_history_store(; AgentStoreRequest) -> AgentStore = ["agents", "history_stores"];
    /// Retrieve a history store
    get retrieve_history_store(store_id) -> AgentStore = ["agents", "history_stores", store_id];
    /// Update a history store
    post update_history_store(store_id; AgentStoreRequest) -> AgentStore =
        ["agents", "history_stores", store_id];
    /// Delete a history store
    delete delete_history_store(store_id) -> Deleted = ["agents", "history_stores", store_id];
    /// Create a memory store
    post create_memory_store(; AgentStoreRequest) -> AgentStore = ["agents", "memory_stores"];
    /// Retrieve a memory store
    get retrieve_memory_store(store_id) -> AgentStore = ["agents", "memory_stores", store_id];
    /// Update a memory store
    post update_memory_store(store_id; AgentStoreRequest) -> AgentStore =
        ["agents", "memory_stores", store_id];
    /// List the notes of a memory store, without their content.
    ///
    /// The API pages this list by `limit` and `after` only.
    list list_memory_notes(store_id) -> Page<MemoryNoteMetadata> =
        ["agents", "memory_stores", store_id, "notes"];
    /// Create a memory note
    post create_memory_note(store_id; CreateMemoryNoteRequest) -> MemoryNote =
        ["agents", "memory_stores", store_id, "notes"];
    /// Retrieve a memory note with its content
    get retrieve_memory_note(store_id, note_id) -> MemoryNote =
        ["agents", "memory_stores", store_id, "notes", note_id];
    /// Replace the content of a memory note
    post update_memory_note(store_id, note_id; UpdateMemoryNoteRequest) -> MemoryNote =
        ["agents", "memory_stores", store_id, "notes", note_id];
} }
