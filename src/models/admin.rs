//! # Administration API Models
//!
//! Data structures of OpenAI's Administration APIs, which organization owners
//! use to manage users, projects, keys, limits, alerts, and more.
//!
//! This module holds users, invites, projects, API keys, rate limits, audit
//! logs and usage. The submodules hold the other resources, and everything is
//! re-exported here.

use crate::models::shapes::{Secret, Unmodeled};
use crate::models::wire::reply;
use crate::{De, Ser};
use serde_json::Value;

/// Groups, roles and role assignments
mod access;
/// Mutual TLS certificates
mod certificates;
/// List parameters and pages
mod common;
/// Customer-managed keys and storage
mod external;
/// Health alerts and their rules
mod health;
/// Safety cases and alerts
mod safety;
/// Profile and settings
mod settings;
/// Spend limits and alerts
mod spend;
/// Costs and Decisions usage
mod usage;
/// Webhook endpoints
mod webhook_endpoints;
/// Workload identity federation
mod workload_identity;

pub use access::*;
pub use certificates::*;
pub use common::*;
pub use external::*;
pub use health::*;
pub use safety::*;
pub use settings::*;
pub use spend::*;
pub use usage::*;
pub use webhook_endpoints::*;
pub use workload_identity::*;

/// Acknowledges that the resource with this ID was deleted
macro_rules! delete_reply {
    ($($(#[$meta:meta])* $name:ident,)+) => {$(
        $(#[$meta])*
        #[derive(Debug, Clone, Ser, De)]
        pub struct $name {
            /// The object type, ending in `.deleted`
            pub object: String,
            /// ID of the deleted resource
            pub id: String,
            /// Whether the resource was deleted
            pub deleted: bool,
        }
    )+};
}

delete_reply! {
    /// Response returned when an invite is deleted.
    InviteDeleteResponse,
    /// Response returned when a user is deleted from the organization.
    UserDeleteResponse,
    /// Response returned when a user is removed from a project.
    ProjectUserDeleteResponse,
    /// Response returned when a service account is deleted from a project.
    ProjectServiceAccountDeleteResponse,
    /// Response returned when an API key is deleted.
    ProjectApiKeyDeleteResponse,
}

/// Paginated list of audit log entries.
pub type AuditLogList = AdminList<AuditLog>;
/// Paginated list of invites.
pub type InviteList = AdminList<Invite>;
/// Paginated list of users.
pub type UserList = AdminList<User>;
/// Paginated list of projects.
pub type ProjectList = AdminList<Project>;
/// Paginated list of project users.
pub type ProjectUserList = AdminList<ProjectUser>;
/// Paginated list of project service accounts.
pub type ProjectServiceAccountList = AdminList<ProjectServiceAccount>;
/// Paginated list of project API keys.
pub type ProjectApiKeyList = AdminList<ProjectApiKey>;
/// Paginated list of project rate limits.
pub type ProjectRateLimitList = AdminList<ProjectRateLimit>;

// ─── Admin API keys ──────────────────────────────────────────────────────────

reply! {
    /// An organization administration API key.
    AdminApiKey {
        /// Always `organization.admin_api_key`
        object: String,
        /// Key ID
        id: String,
        /// Name
        name: Option<String>,
        /// The key with its middle left out
        #[serde(default, skip_serializing_if = "Option::is_none")]
        redacted_value: Option<String>,
        /// The secret. Only in the reply to the create call.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        value: Option<Secret>,
        /// Unix time in seconds when the key was created
        #[serde(default)]
        created_at: Option<u64>,
        /// Unix time in seconds when the key expires
        #[serde(default)]
        expires_at: Option<u64>,
        /// Unix time in seconds when the key was last used
        #[serde(default)]
        last_used_at: Option<u64>,
        /// The user who owns the key
        #[serde(default)]
        owner: Option<Value>,
    }
}

/// Request to create an organization administration API key.
#[derive(Debug, Clone, Default, Ser, De)]
pub struct CreateAdminApiKeyRequest {
    /// Name
    pub name: String,
    /// Seconds until the key expires. Left out, it doesn't expire.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expires_in_seconds: Option<u64>,
}

// ─── Audit Logs ──────────────────────────────────────────────────────────────

reply! {
    /// A single audit log entry.
    ///
    /// The details of the event are in a field named after its type, which
    /// [`Self::event_details`] reads.
    AuditLog {
        /// Unique identifier for the audit log event.
        id: String,
        /// The event type, such as `project.archived`.
        #[serde(rename = "type")]
        type_field: String,
        /// Unix time in seconds of the event.
        effective_at: u64,
        /// The project associated with the event, if applicable.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        project: Option<Value>,
        /// The actor who performed the action.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        actor: Option<Value>,
    }
}

impl AuditLog {
    /// The details of the event
    #[must_use]
    pub fn event_details(&self) -> Option<&Value> {
        self.extra.get(&self.type_field)
    }
}

/// Query parameters for listing audit logs.
#[derive(Debug, Clone, Default, Ser, De)]
pub struct ListAuditLogsParams {
    /// Maximum number of audit log entries to return.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
    /// Cursor for pagination – return entries after this ID.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
    /// Cursor for pagination – return entries before this ID.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub before: Option<String>,
    /// Filter by time: an object with any of `gt`, `gte`, `lt` and `lte`, each a
    /// Unix time in seconds.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub effective_at: Option<Value>,
    /// Filter by project IDs.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub project_ids: Option<Vec<String>>,
    /// Filter by event types.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub event_types: Option<Vec<String>>,
    /// Filter by actor IDs.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub actor_ids: Option<Vec<String>>,
    /// Filter by actor email addresses.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub actor_emails: Option<Vec<String>>,
    /// Filter by the IDs of the affected resources.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resource_ids: Option<Vec<String>>,
    /// Return only events of the tenant the organization belongs to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tenant_only: Option<bool>,
}

// ─── Invites ─────────────────────────────────────────────────────────────────

/// Membership in a project, granted when an invite is accepted
#[derive(Debug, Clone, PartialEq, Eq, Ser, De)]
pub struct InviteProject {
    /// Project ID
    pub id: String,
    /// Role in the project, `member` or `owner`
    pub role: String,
}

reply! {
    /// An organization invite.
    Invite {
        /// The object type, always `"organization.invite"`.
        object: String,
        /// Unique identifier for the invite.
        id: String,
        /// The email address the invite was sent to.
        email: String,
        /// The role assigned to the invited user.
        role: String,
        /// The status of the invite (e.g., `"pending"`, `"accepted"`, `"expired"`).
        status: String,
        /// Unix timestamp (in seconds) when the invite was created.
        created_at: u64,
        /// Unix timestamp (in seconds) when the invite expires.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        expires_at: Option<u64>,
        /// Unix timestamp (in seconds) when the invite was accepted, if applicable.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        accepted_at: Option<u64>,
        /// Projects the user joins by accepting the invite.
        #[serde(default)]
        projects: Vec<InviteProject>,
    }
}

/// Request body for creating a new invite.
#[derive(Debug, Clone, Default, Ser, De)]
pub struct CreateInviteRequest {
    /// The email address to invite.
    pub email: String,
    /// The role to assign to the invited user (e.g., `"owner"`, `"reader"`).
    pub role: String,
    /// Projects the user joins by accepting the invite.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub projects: Vec<InviteProject>,
}

impl CreateInviteRequest {
    /// Invite an email address with an organization role
    #[must_use]
    pub fn new(email: impl Into<String>, role: impl Into<String>) -> Self {
        Self {
            email: email.into(),
            role: role.into(),
            projects: Vec::new(),
        }
    }

    /// Add a project the user joins, with the role `member` or `owner`
    #[must_use]
    pub fn with_project(mut self, id: impl Into<String>, role: impl Into<String>) -> Self {
        self.projects.push(InviteProject {
            id: id.into(),
            role: role.into(),
        });
        self
    }
}

// ─── Users ───────────────────────────────────────────────────────────────────

reply! {
    /// An organization user (member). Further details are in `extra`.
    User {
        /// The object type, always `"organization.user"`.
        object: String,
        /// Unique identifier for the user.
        id: String,
        /// The user's display name.
        name: Option<String>,
        /// The user's email address.
        email: Option<String>,
        /// The user's role in the organization.
        role: Option<String>,
        /// Unix timestamp (in seconds) when the user was added.
        added_at: u64,
        /// Whether this is a service account.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        is_service_account: Option<bool>,
        /// Whether the user is managed through SCIM.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        is_scim_managed: Option<bool>,
        /// Unix timestamp (in seconds) when the user last used an API key.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        api_key_last_used_at: Option<u64>,
    }
}

/// Request body for changing a user. Set at least one field.
#[derive(Debug, Clone, Default, Ser, De)]
pub struct UpdateUserRequest {
    /// The new role for the user, `owner` or `reader`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    /// ID of a role to assign to the user.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role_id: Option<String>,
    /// Technical level of the user.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub technical_level: Option<String>,
    /// Developer persona of the user.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub developer_persona: Option<String>,
}

impl UpdateUserRequest {
    /// Change the user's role, `owner` or `reader`
    #[must_use]
    pub fn new(role: impl Into<String>) -> Self {
        Self {
            role: Some(role.into()),
            ..Self::default()
        }
    }
}

// ─── Projects ────────────────────────────────────────────────────────────────

reply! {
    /// An organization project.
    Project {
        /// The object type, always `"organization.project"`.
        object: String,
        /// Unique identifier for the project.
        id: String,
        /// The project name.
        name: Option<String>,
        /// Unix timestamp (in seconds) when the project was created.
        created_at: u64,
        /// Unix timestamp (in seconds) when the project was archived, if applicable.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        archived_at: Option<u64>,
        /// The project status (e.g., `"active"`, `"archived"`).
        status: Option<String>,
        /// The external key the project uses.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        external_key_id: Option<String>,
        /// Data residency, such as `GLOBAL` or `EU_STORAGE_PROCESSING`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        residency: Option<String>,
        /// Saved access program settings.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        access_programs: Option<ProjectAccessPrograms>,
    }
}

/// Access programs of a project
#[derive(Debug, Clone, Default, PartialEq, Eq, Ser, De)]
pub struct ProjectAccessPrograms {
    /// Cyber access. Reads as `standard`, `daybreak_blue`, `daybreak_red` or
    /// `organization_managed`; the API lets you set the first two.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cyber: Option<String>,
}

/// Request body for creating a new project.
#[derive(Debug, Clone, Default, Ser, De)]
pub struct CreateProjectRequest {
    /// The name of the project to create.
    pub name: String,
    /// Data residency, such as `EU_STORAGE_PROCESSING`. The organization needs
    /// access to it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub residency: Option<String>,
    /// Data residency region.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub geography: Option<String>,
    /// The external key the project uses.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub external_key_id: Option<String>,
}

impl CreateProjectRequest {
    /// Create a project with this name
    #[must_use]
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            ..Self::default()
        }
    }

    /// Set the data residency, such as `EU_STORAGE_PROCESSING`
    #[must_use]
    pub fn with_residency(mut self, residency: impl Into<String>) -> Self {
        self.residency = Some(residency.into());
        self
    }

    /// Set the external key the project uses
    #[must_use]
    pub fn with_external_key_id(mut self, id: impl Into<String>) -> Self {
        self.external_key_id = Some(id.into());
        self
    }
}

/// Request body for updating a project. Fields left out keep their value.
#[derive(Debug, Clone, Default, Ser, De)]
pub struct UpdateProjectRequest {
    /// The new name for the project.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The external key the project uses.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub external_key_id: Option<String>,
    /// Access programs to change.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub access_programs: Option<ProjectAccessPrograms>,
}

impl UpdateProjectRequest {
    /// Rename the project
    #[must_use]
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: Some(name.into()),
            ..Self::default()
        }
    }
}

// ─── Project Users ───────────────────────────────────────────────────────────

reply! {
    /// A user within a project.
    ProjectUser {
        /// The object type, always `"organization.project.user"`.
        object: String,
        /// Unique identifier for the user.
        id: String,
        /// The user's display name.
        name: Option<String>,
        /// The user's email address.
        email: Option<String>,
        /// The user's role in the project.
        role: String,
        /// Unix timestamp (in seconds) when the user was added to the project.
        added_at: u64,
    }
}

/// Request body for adding a user to a project, by ID or by email address.
#[derive(Debug, Clone, Default, Ser, De)]
pub struct CreateProjectUserRequest {
    /// The ID of the user to add.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_id: Option<String>,
    /// The email address of the user to add.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
    /// The role to assign to the user in the project.
    pub role: String,
}

impl CreateProjectUserRequest {
    /// Add the user with this ID, with the role `member` or `owner`
    #[must_use]
    pub fn new(user_id: impl Into<String>, role: impl Into<String>) -> Self {
        Self {
            user_id: Some(user_id.into()),
            email: None,
            role: role.into(),
        }
    }

    /// Add the user with this email address, with the role `member` or `owner`
    #[must_use]
    pub fn by_email(email: impl Into<String>, role: impl Into<String>) -> Self {
        Self {
            user_id: None,
            email: Some(email.into()),
            role: role.into(),
        }
    }
}

/// Request body for updating a project user's role.
#[derive(Debug, Clone, Ser, De)]
pub struct UpdateProjectUserRequest {
    /// The new role for the user in the project.
    pub role: String,
}

// ─── Project Service Accounts ────────────────────────────────────────────────

/// A service account within a project.
#[derive(Debug, Clone, Ser, De)]
pub struct ProjectServiceAccount {
    /// The object type, always `"organization.project.service_account"`.
    pub object: String,
    /// Unique identifier for the service account.
    pub id: String,
    /// The service account name.
    pub name: String,
    /// The service account's role in the project.
    pub role: String,
    /// Unix timestamp (in seconds) when the service account was created.
    pub created_at: u64,
}

/// Request body for creating a new service account in a project.
#[derive(Debug, Clone, Default, Ser, De)]
pub struct CreateProjectServiceAccountRequest {
    /// The name of the service account to create.
    pub name: String,
    /// Create the account without an API key and without a project role.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub create_service_account_only: Option<bool>,
    /// Seconds until the first API key expires. Left out, it doesn't expire.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_in_seconds: Option<u64>,
    /// Hard monthly spend limit of the first API key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spend_limit: Option<MonthlySpend>,
}

impl CreateProjectServiceAccountRequest {
    /// Create a service account with this name
    #[must_use]
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            ..Self::default()
        }
    }
}

/// Response returned when a service account is created, including the API key.
#[derive(Clone, Ser, De)]
pub struct ProjectServiceAccountCreateResponse {
    /// The object type, always `"organization.project.service_account"`.
    pub object: String,
    /// Unique identifier for the newly created service account.
    pub id: String,
    /// The service account name.
    pub name: String,
    /// The role assigned to the service account.
    pub role: String,
    /// Unix timestamp (in seconds) when the service account was created.
    pub created_at: u64,
    /// The API key created for the service account (only returned at creation
    /// time), or `null` if the account was created without one.
    #[serde(default)]
    pub api_key: Value,
}

impl std::fmt::Debug for ProjectServiceAccountCreateResponse {
    /// Leaves out the API key, so that it doesn't end up in logs
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ProjectServiceAccountCreateResponse")
            .field("id", &self.id)
            .field("name", &self.name)
            .field("role", &self.role)
            .field("created_at", &self.created_at)
            .finish_non_exhaustive()
    }
}

// ─── Project API Keys ────────────────────────────────────────────────────────

reply! {
    /// An API key within a project.
    ProjectApiKey {
        /// The object type, always `"organization.project.api_key"`.
        object: String,
        /// The redacted value of the API key.
        redacted_value: String,
        /// The name of the API key, if set.
        #[serde(skip_serializing_if = "Option::is_none")]
        name: Option<String>,
        /// Unix timestamp (in seconds) when the API key was created.
        created_at: u64,
        /// Unique identifier for the API key.
        id: String,
        /// The owner of the API key (user or service account).
        owner: Value,
        /// `active` or `inactive`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        status: Option<String>,
        /// Whether the owner has access to the project now: `active` or `inactive`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        owner_project_access: Option<String>,
        /// Unix timestamp (in seconds) when the API key was last used.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        last_used_at: Option<u64>,
        /// Unix timestamp (in seconds) when the API key expires.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        expires_at: Option<u64>,
        /// Unix timestamp (in seconds) when the API key was deleted.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        deleted_at: Option<u64>,
        /// Hard monthly spend limit of the key.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        spend_limit: Option<SpendLimit>,
    }
}

// ─── Project Rate Limits ─────────────────────────────────────────────────────

reply! {
    /// A rate limit configuration for a model within a project.
    ProjectRateLimit {
        /// The object type, always `"project.rate_limit"`.
        object: String,
        /// Unique identifier for the rate limit.
        id: String,
        /// The model this rate limit applies to.
        model: String,
        /// Maximum number of requests per minute.
        max_requests_per_1_minute: u64,
        /// Maximum number of tokens per minute.
        max_tokens_per_1_minute: u64,
        /// Maximum number of images per minute, if applicable.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        max_images_per_1_minute: Option<u64>,
        /// Maximum audio megabytes per minute, if applicable.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        max_audio_megabytes_per_1_minute: Option<f64>,
        /// Maximum number of requests per day, if applicable.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        max_requests_per_1_day: Option<u64>,
        /// Maximum number of batch input tokens per day, if applicable.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        batch_1_day_max_input_tokens: Option<u64>,
    }
}

/// Request body for updating a project rate limit.
#[derive(Debug, Clone, Default, Ser, De)]
pub struct UpdateProjectRateLimitRequest {
    /// New maximum number of requests per minute.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_requests_per_1_minute: Option<u64>,
    /// New maximum number of tokens per minute.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_tokens_per_1_minute: Option<u64>,
    /// New maximum number of images per minute.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_images_per_1_minute: Option<u64>,
    /// New maximum audio megabytes per minute.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_audio_megabytes_per_1_minute: Option<f64>,
    /// New maximum number of requests per day.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_requests_per_1_day: Option<u64>,
    /// New maximum number of batch input tokens per day.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub batch_1_day_max_input_tokens: Option<u64>,
}

// ─── Usage ───────────────────────────────────────────────────────────────────

/// A single time bucket of usage data.
#[derive(Debug, Clone, Ser, De)]
pub struct UsageBucket {
    /// The object type, always `"bucket"`.
    pub object: String,
    /// Unix timestamp (in seconds) for the start of the bucket.
    pub start_time: u64,
    /// Unix timestamp (in seconds) for the end of the bucket.
    pub end_time: u64,
    /// The usage results within this time bucket.
    pub results: Vec<Value>,
}

/// Response from a usage query.
#[derive(Debug, Clone, Ser, De)]
pub struct UsageResponse {
    /// The object type, always `"page"`.
    pub object: String,
    /// The list of usage buckets.
    pub data: Vec<UsageBucket>,
    /// Whether there are more results available after this page.
    pub has_more: bool,
    /// The cursor for the next page, if available.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_page: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_audit_log_deserialize() {
        let json = r#"{
            "id": "audit-log-123",
            "type": "api_key.created",
            "effective_at": 1704067200,
            "project": null,
            "actor": {"type": "user", "id": "user-1"},
            "api_key": null,
            "details": null
        }"#;
        let log: AuditLog = serde_json::from_str(json).unwrap();
        assert_eq!(log.id, "audit-log-123");
        assert_eq!(log.type_field, "api_key.created");
        assert_eq!(log.effective_at, 1_704_067_200);
    }

    #[test]
    fn test_audit_log_list_deserialize() {
        let json = r#"{
            "object": "list",
            "data": [],
            "first_id": null,
            "last_id": null,
            "has_more": false
        }"#;
        let list: AuditLogList = serde_json::from_str(json).unwrap();
        assert_eq!(list.object, "list");
        assert_eq!(list.data.len(), 0);
        assert!(!list.has_more);
    }

    #[test]
    fn test_invite_roundtrip() {
        let invite = Invite {
            object: "organization.invite".to_string(),
            id: "invite-123".to_string(),
            email: "user@example.com".to_string(),
            role: "reader".to_string(),
            status: "pending".to_string(),
            created_at: 1_700_000_000,
            expires_at: Some(1_700_086_400),
            accepted_at: None,
            projects: Vec::new(),
            extra: Unmodeled::default(),
        };
        let json = serde_json::to_string(&invite).unwrap();
        let deserialized: Invite = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.id, "invite-123");
        assert_eq!(deserialized.email, "user@example.com");
        assert!(deserialized.accepted_at.is_none());
    }

    #[test]
    fn test_create_invite_request_serialize() {
        let req = CreateInviteRequest::new("new@example.com", "owner");
        let json = serde_json::to_value(&req).unwrap();
        assert_eq!(json["email"], "new@example.com");
        assert_eq!(json["role"], "owner");
    }

    #[test]
    fn test_user_deserialize() {
        let json = r#"{
            "object": "organization.user",
            "id": "user-abc",
            "name": "Test User",
            "email": "test@example.com",
            "role": "owner",
            "added_at": 1700000000
        }"#;
        let user: User = serde_json::from_str(json).unwrap();
        assert_eq!(user.id, "user-abc");
        assert_eq!(user.name.as_deref(), Some("Test User"));
        assert_eq!(user.role.as_deref(), Some("owner"));
    }

    #[test]
    fn test_project_roundtrip() {
        let project = Project {
            object: "organization.project".to_string(),
            id: "proj-123".to_string(),
            name: Some("My Project".to_string()),
            created_at: 1_700_000_000,
            archived_at: None,
            status: Some("active".to_string()),
            external_key_id: None,
            residency: None,
            access_programs: None,
            extra: Unmodeled::default(),
        };
        let json = serde_json::to_string(&project).unwrap();
        assert!(!json.contains("archived_at"));
        let deserialized: Project = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.name.as_deref(), Some("My Project"));
        assert_eq!(deserialized.status.as_deref(), Some("active"));
    }

    #[test]
    fn test_project_rate_limit_optional_fields() {
        let json = r#"{
            "object": "project.rate_limit",
            "id": "rl-123",
            "model": "gpt-4",
            "max_requests_per_1_minute": 500,
            "max_tokens_per_1_minute": 100000,
            "max_images_per_1_minute": null,
            "max_audio_megabytes_per_1_minute": null,
            "max_requests_per_1_day": null,
            "batch": null
        }"#;
        let rl: ProjectRateLimit = serde_json::from_str(json).unwrap();
        assert_eq!(rl.model, "gpt-4");
        assert_eq!(rl.max_requests_per_1_minute, 500);
        assert!(rl.max_images_per_1_minute.is_none());
    }

    #[test]
    fn test_usage_response_deserialize() {
        let json = r#"{
            "object": "page",
            "data": [
                {
                    "object": "bucket",
                    "start_time": 1700000000,
                    "end_time": 1700003600,
                    "results": [{"input_tokens": 100, "output_tokens": 50}]
                }
            ],
            "has_more": false,
            "next_page": null
        }"#;
        let resp: UsageResponse = serde_json::from_str(json).unwrap();
        assert_eq!(resp.data.len(), 1);
        assert_eq!(resp.data[0].start_time, 1_700_000_000);
        assert!(!resp.has_more);
    }

    #[test]
    fn test_list_admin_params_default() {
        let params = ListAdminParams::default();
        assert!(params.limit.is_none());
        assert!(params.after.is_none());
        assert!(params.before.is_none());
    }

    #[test]
    fn test_list_audit_logs_params_skip_none() {
        let params = ListAuditLogsParams::default();
        let json = serde_json::to_value(&params).unwrap();
        // All fields are None by default, so the serialized JSON should be an empty object.
        assert_eq!(json, serde_json::json!({}));
    }

    #[test]
    fn test_update_project_rate_limit_partial() {
        let req = UpdateProjectRateLimitRequest {
            max_requests_per_1_minute: Some(1000),
            max_audio_megabytes_per_1_minute: Some(25.5),
            ..UpdateProjectRateLimitRequest::default()
        };
        let json = serde_json::to_value(&req).unwrap();
        assert_eq!(json["max_requests_per_1_minute"], 1000);
        assert_eq!(json["max_audio_megabytes_per_1_minute"], 25.5);
        assert!(json.get("max_tokens_per_1_minute").is_none());
    }

    #[test]
    fn test_project_service_account_create_response() {
        let json = r#"{
            "object": "organization.project.service_account",
            "id": "sa-123",
            "name": "my-service-account",
            "role": "member",
            "created_at": 1700000000,
            "api_key": {"value": "sk-proj-xxx", "name": "Secret Key", "id": "key-1"}
        }"#;
        let resp: ProjectServiceAccountCreateResponse = serde_json::from_str(json).unwrap();
        assert_eq!(resp.id, "sa-123");
        assert_eq!(resp.name, "my-service-account");
        assert!(resp.api_key.is_object());
    }

    #[test]
    fn test_project_api_key_deserialize() {
        let json = r#"{
            "object": "organization.project.api_key",
            "redacted_value": "sk-proj-...abc",
            "name": "My Key",
            "created_at": 1700000000,
            "id": "key-123",
            "owner": {"type": "user", "user": {"id": "user-1", "name": "Alice"}}
        }"#;
        let key: ProjectApiKey = serde_json::from_str(json).unwrap();
        assert_eq!(key.redacted_value, "sk-proj-...abc");
        assert_eq!(key.name, Some("My Key".to_string()));
        assert!(key.owner.is_object());
    }

    #[test]
    fn test_delete_responses_serialize() {
        let invite_del = InviteDeleteResponse {
            object: "organization.invite.deleted".to_string(),
            id: "invite-1".to_string(),
            deleted: true,
        };
        let user_del = UserDeleteResponse {
            object: "organization.user.deleted".to_string(),
            id: "user-1".to_string(),
            deleted: true,
        };
        let proj_user_del = ProjectUserDeleteResponse {
            object: "organization.project.user.deleted".to_string(),
            id: "user-2".to_string(),
            deleted: true,
        };
        let sa_del = ProjectServiceAccountDeleteResponse {
            object: "organization.project.service_account.deleted".to_string(),
            id: "sa-1".to_string(),
            deleted: true,
        };
        let key_del = ProjectApiKeyDeleteResponse {
            object: "organization.project.api_key.deleted".to_string(),
            id: "key-1".to_string(),
            deleted: true,
        };

        assert!(invite_del.deleted);
        assert!(user_del.deleted);
        assert!(proj_user_del.deleted);
        assert!(sa_del.deleted);
        assert!(key_del.deleted);
    }
}
