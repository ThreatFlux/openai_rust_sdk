//! History stores, memory stores and memory notes

use crate::models::shapes::{Unmodeled, setters};
use crate::{De, Ser};
use serde_json::{Map, Value};
use std::collections::HashMap;

/// A history store or a memory store.
#[derive(Debug, Clone, Ser, De)]
pub struct AgentStore {
    /// ID of the store.
    pub id: String,
    /// Creation time as a Unix timestamp.
    pub created_at: u64,
    /// Name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Key-value pairs attached to the resource.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metadata: Option<HashMap<String, String>>,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

/// Creates or updates a history store or a memory store.
#[derive(Debug, Clone, Default, Ser, De)]
#[non_exhaustive]
pub struct AgentStoreRequest {
    /// Name of the store.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Key-value pairs attached to the resource.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metadata: Option<HashMap<String, String>>,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

impl AgentStoreRequest {
    /// Start empty; every field is optional.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

setters! {
    AgentStoreRequest {
        with_name(name: into String);
        with_metadata(metadata: HashMap<String, String>);
    }
}

/// A memory note with its content.
#[derive(Debug, Clone, Ser, De)]
pub struct MemoryNote {
    /// ID of the resource.
    pub id: String,
    /// Path in the store.
    pub path: String,
    /// Text of the note.
    pub content: String,
    /// Revision number, which grows with each change.
    pub revision: u64,
    /// Creation time as a Unix timestamp.
    pub created_at: u64,
    /// Time of the last change as a Unix timestamp.
    pub updated_at: u64,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

/// A memory note without its content, as lists return it.
#[derive(Debug, Clone, Ser, De)]
pub struct MemoryNoteMetadata {
    /// ID of the resource.
    pub id: String,
    /// Path in the store.
    pub path: String,
    /// Revision number, which grows with each change.
    pub revision: u64,
    /// Creation time as a Unix timestamp.
    pub created_at: u64,
    /// Time of the last change as a Unix timestamp.
    pub updated_at: u64,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

/// Creates a memory note.
#[derive(Debug, Clone, Ser, De)]
#[non_exhaustive]
pub struct CreateMemoryNoteRequest {
    /// Where to keep the note in the store.
    pub path: String,
    /// Text of the note.
    pub content: String,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

impl CreateMemoryNoteRequest {
    /// Create it from the required fields.
    #[must_use]
    pub fn new(path: impl Into<String>, content: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            content: content.into(),
            extra: Unmodeled::default(),
        }
    }
}

/// Replaces the content of a memory note.
#[derive(Debug, Clone, Ser, De)]
#[non_exhaustive]
pub struct UpdateMemoryNoteRequest {
    /// New text of the note.
    pub content: String,
    /// Revision the change is based on. The update fails if the note has moved on.
    pub expected_revision: u64,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

impl UpdateMemoryNoteRequest {
    /// Create it from the required fields.
    #[must_use]
    pub fn new(content: impl Into<String>, expected_revision: u64) -> Self {
        Self {
            content: content.into(),
            expected_revision,
            extra: Unmodeled::default(),
        }
    }
}
