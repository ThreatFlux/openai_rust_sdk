//! ChatKit sessions and their settings

use crate::models::shapes::{Secret, Unmodeled, setters, string_enum};
use crate::{De, Ser};
use serde_json::{Map, Value};

string_enum! {
    /// State of a session.
    pub enum ChatKitSessionStatus {
        /// `active`.
        Active = "active",
        /// `expired`.
        Expired = "expired",
        /// `cancelled`.
        Cancelled = "cancelled",
    }
}

/// Represents a ChatKit session and its resolved configuration.
#[derive(Debug, Clone, Ser, De)]
pub struct ChatKitSession {
    /// Identifier for the ChatKit session.
    pub id: String,
    /// Type discriminator that is always `chatkit.session`.
    pub object: String,
    /// Unix timestamp (in seconds) for when the session expires.
    pub expires_at: u64,
    /// Ephemeral client secret that authenticates session requests.
    pub client_secret: Secret,
    /// Workflow metadata for the session.
    pub workflow: ChatKitWorkflow,
    /// User identifier associated with the session.
    pub user: String,
    /// Resolved rate limit values.
    pub rate_limits: SessionRateLimits,
    /// Convenience copy of the per-minute request limit.
    pub max_requests_per_1_minute: u64,
    /// Current lifecycle state of the session.
    pub status: ChatKitSessionStatus,
    /// Resolved ChatKit feature configuration for the session.
    pub chatkit_configuration: ChatKitConfiguration,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

/// Workflow metadata and state returned for the session.
#[derive(Debug, Clone, Ser, De)]
pub struct ChatKitWorkflow {
    /// Identifier of the workflow backing the session.
    pub id: String,
    /// Version.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    /// Variables passed to the workflow.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state_variables: Option<Map<String, Value>>,
    /// Tracing settings applied to the workflow.
    pub tracing: WorkflowTracing,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

/// Controls diagnostic tracing during the session.
#[derive(Debug, Clone, Default, Ser, De)]
#[non_exhaustive]
pub struct WorkflowTracing {
    /// Indicates whether tracing is enabled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

impl WorkflowTracing {
    /// Start empty; every field is optional.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

setters! {
    WorkflowTracing {
        with_enabled(enabled: bool);
    }
}

/// Active per-minute request limit for the session.
#[derive(Debug, Clone, Default, Ser, De)]
#[non_exhaustive]
pub struct SessionRateLimits {
    /// Maximum allowed requests per one-minute window.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_requests_per_1_minute: Option<u64>,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

impl SessionRateLimits {
    /// Start empty; every field is optional.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

setters! {
    SessionRateLimits {
        with_max_requests_per_1_minute(max_requests_per_1_minute: u64);
    }
}

/// ChatKit configuration for the session.
#[derive(Debug, Clone, Default, Ser, De)]
#[non_exhaustive]
pub struct ChatKitConfiguration {
    /// Automatic thread titling preferences.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub automatic_thread_titling: Option<ThreadTitling>,
    /// Upload settings for the session.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file_upload: Option<FileUploads>,
    /// History retention configuration.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub history: Option<ThreadHistory>,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

impl ChatKitConfiguration {
    /// Start empty; every field is optional.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

setters! {
    ChatKitConfiguration {
        with_automatic_thread_titling(automatic_thread_titling: ThreadTitling);
        with_file_upload(file_upload: FileUploads);
        with_history(history: ThreadHistory);
    }
}

/// Automatic thread title preferences for the session.
#[derive(Debug, Clone, Default, Ser, De)]
#[non_exhaustive]
pub struct ThreadTitling {
    /// Whether automatic thread titling is enabled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

impl ThreadTitling {
    /// Start empty; every field is optional.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

setters! {
    ThreadTitling {
        with_enabled(enabled: bool);
    }
}

/// Upload permissions and limits applied to the session.
#[derive(Debug, Clone, Default, Ser, De)]
#[non_exhaustive]
pub struct FileUploads {
    /// Indicates if uploads are enabled for the session.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,
    /// Maximum size in megabytes for each uploaded file. Defaults to 512 MB, which is the
    /// maximum allowable size.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_file_size: Option<u64>,
    /// Maximum number of files that can be uploaded to the session. Defaults to 10.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_files: Option<u64>,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

impl FileUploads {
    /// Start empty; every field is optional.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

setters! {
    FileUploads {
        with_enabled(enabled: bool);
        with_max_file_size(max_file_size: u64);
        with_max_files(max_files: u64);
    }
}

/// History retention preferences returned for the session.
#[derive(Debug, Clone, Default, Ser, De)]
#[non_exhaustive]
pub struct ThreadHistory {
    /// Indicates if chat history is persisted for the session.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,
    /// Number of recent ChatKit threads users have access to. Defaults to unlimited when unset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recent_threads: Option<u64>,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

impl ThreadHistory {
    /// Start empty; every field is optional.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

setters! {
    ThreadHistory {
        with_enabled(enabled: bool);
        with_recent_threads(recent_threads: u64);
    }
}

/// Workflow reference and overrides applied to the chat session.
#[derive(Debug, Clone, Ser, De)]
#[non_exhaustive]
pub struct WorkflowReference {
    /// Identifier for the workflow invoked by the session.
    pub id: String,
    /// Specific workflow version to run. Defaults to the latest deployed version.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    /// State variables forwarded to the workflow. Keys may be up to 64 characters, values must
    /// be primitive types, and the map defaults to an empty object.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state_variables: Option<Map<String, Value>>,
    /// Optional tracing overrides for the workflow invocation. When omitted, tracing is enabled
    /// by default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tracing: Option<WorkflowTracing>,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

impl WorkflowReference {
    /// Create it from the required fields.
    #[must_use]
    pub fn new(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            version: None,
            state_variables: None,
            tracing: None,
            extra: Unmodeled::default(),
        }
    }
}

setters! {
    WorkflowReference {
        with_version(version: into String);
        with_state_variables(state_variables: Map<String, Value>);
        with_tracing(tracing: WorkflowTracing);
    }
}

/// Controls when the session expires relative to an anchor timestamp.
#[derive(Debug, Clone, Ser, De)]
#[non_exhaustive]
pub struct SessionLifetime {
    /// Base timestamp used to calculate expiration. Currently fixed to `created_at`.
    pub anchor: String,
    /// Number of seconds after the anchor when the session expires.
    pub seconds: u64,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

impl SessionLifetime {
    /// Create it from the required fields.
    #[must_use]
    pub fn new(seconds: u64) -> Self {
        Self {
            anchor: "created_at".to_string(),
            seconds,
            extra: Unmodeled::default(),
        }
    }
}

/// Parameters for provisioning a new ChatKit session.
#[derive(Debug, Clone, Ser, De)]
#[non_exhaustive]
pub struct CreateChatKitSessionRequest {
    /// Workflow that powers the session.
    pub workflow: WorkflowReference,
    /// A free-form string that identifies your end user; ensures this Session can access other
    /// objects that have the same `user` scope.
    pub user: String,
    /// Optional override for session expiration timing in seconds from creation. Defaults to 10
    /// minutes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_after: Option<SessionLifetime>,
    /// Optional override for per-minute request limits. When omitted, defaults to 10.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rate_limits: Option<SessionRateLimits>,
    /// Optional overrides for ChatKit runtime configuration features.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chatkit_configuration: Option<ChatKitConfiguration>,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

impl CreateChatKitSessionRequest {
    /// Create it from the required fields.
    #[must_use]
    pub fn new(workflow: WorkflowReference, user: impl Into<String>) -> Self {
        Self {
            workflow,
            user: user.into(),
            expires_after: None,
            rate_limits: None,
            chatkit_configuration: None,
            extra: Unmodeled::default(),
        }
    }
}

setters! {
    CreateChatKitSessionRequest {
        with_expires_after(expires_after: SessionLifetime);
        with_rate_limits(rate_limits: SessionRateLimits);
        with_chatkit_configuration(chatkit_configuration: ChatKitConfiguration);
    }
}
