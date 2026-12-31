//! # Administration API
//!
//! Client for the OpenAI Administration APIs. It needs an admin API key, except
//! for [`AdminApi::project_webhook_endpoints`], [`AdminApi::retrieve_safety_case`]
//! and [`AdminApi::retrieve_safety_alert`], which take a project API key. Use a
//! separate client for them. [`AdminApi::webhook_endpoints`] is for the endpoints of
//! the organization, and takes the admin key.
//!
//! Users, invites, projects, audit logs, usage and costs are methods of
//! [`AdminApi`], and so are a few single calls. The other resources have a handle,
//! for the organization or for one project:
//!
//! ```rust,no_run
//! use openai_rust_sdk::api::admin::AdminApi;
//! use openai_rust_sdk::api::common::ApiClientConstructors;
//! use openai_rust_sdk::models::admin::{CreateWebhookEndpointRequest, MonthlySpend, UpdateSpendLimitRequest};
//!
//! # async fn run() -> openai_rust_sdk::Result<()> {
//! // Calls for the organization, or for one of its projects, take an admin key.
//! let admin = AdminApi::new("your-admin-key")?;
//! let limit = UpdateSpendLimitRequest::new(MonthlySpend::usd_cents(50_000));
//! admin.project("proj_123").spend_limit().update(&limit).await?;
//!
//! // A project's own webhook endpoints take the API key of that project.
//! let project = AdminApi::new("your-project-key")?;
//! let endpoint = project
//!     .project_webhook_endpoints()
//!     .create(&CreateWebhookEndpointRequest::new(
//!         "Finished responses",
//!         "https://example.com/webhooks",
//!         vec!["response.completed".to_string()],
//!     ))
//!     .await?;
//! // Shown only once, and left out of `Debug` output
//! let secret = endpoint.signing_secret.as_ref().map(|secret| secret.expose());
//! assert!(secret.is_some());
//! # Ok(())
//! # }
//! ```

use crate::api::base::HttpClient;
use crate::api::common::{ApiClientConstructors, build_list_query_params};
use crate::error::{OpenAIError, Result};
use crate::models::admin::{
    AdminApiKey, AdminResourceList, ApiKeyExpiryPolicy, AuditLogList, BucketPage, CostResult,
    CreateAdminApiKeyRequest, CreateInviteRequest, CreateProjectRequest,
    CreateProjectServiceAccountRequest, CreateProjectUserRequest,
    CreateServiceAccountApiKeyRequest, DecisionsUsageResult, HealthAlert, Invite,
    InviteDeleteResponse, InviteList, ListAdminParams, ListAuditLogsParams, Project, ProjectApiKey,
    ProjectApiKeyDeleteResponse, ProjectApiKeyList, ProjectList, ProjectRateLimit,
    ProjectRateLimitList, ProjectServiceAccount, ProjectServiceAccountCreateResponse,
    ProjectServiceAccountDeleteResponse, ProjectServiceAccountList, ProjectUser,
    ProjectUserDeleteResponse, ProjectUserList, SafetyAlert, SafetyCase, ServiceAccountApiKey,
    UpdateProjectApiKeyRequest, UpdateProjectRateLimitRequest, UpdateProjectRequest,
    UpdateProjectServiceAccountRequest, UpdateProjectUserRequest, UpdateUserRequest, UsageResponse,
    User, UserDeleteResponse, UserList,
};
use reqwest::Method;
use serde::de::DeserializeOwned;
use serde_json::Value;
use std::fmt::Write;

/// Plain JSON calls of earlier versions
mod json;
/// Typed resource handles
mod resources;

pub use resources::*;

/// Administration API client for managing organization resources
pub struct AdminApi {
    /// Shared HTTP client for making requests
    client: HttpClient,
}

impl ApiClientConstructors for AdminApi {
    fn from_http_client(http_client: HttpClient) -> Self {
        Self {
            client: http_client,
        }
    }
}

/// Settings and resources of one project. Made by [`AdminApi::project`].
#[derive(Debug, Clone)]
pub struct ProjectAdmin<'a> {
    /// Client that sends the requests
    http: &'a HttpClient,
    /// Escaped project ID
    project_id: String,
}

/// Escape an ID so that it stays one segment of a path
fn path_segment(id: &str) -> String {
    id.bytes()
        .fold(String::with_capacity(id.len()), |mut out, byte| {
            if byte.is_ascii_alphanumeric() || b"-_.~@:".contains(&byte) {
                out.push(byte.into());
            } else {
                // Writing to a String can't fail
                let _ = write!(out, "%{byte:02X}");
            }
            out
        })
}

/// Refuse a path with an empty or dot segment. Only an ID can put one there, and
/// the request would go to another endpoint: `projects/../users/u1` is
/// `users/u1`.
fn checked(path: String) -> Result<String> {
    if path
        .trim_start_matches('/')
        .split('/')
        .any(|segment| matches!(segment, "" | "." | ".."))
    {
        return Err(OpenAIError::invalid_request(format!(
            "Invalid identifier in request path: {path}"
        )));
    }
    Ok(path)
}

/// Read a list with optional parameters
async fn list<T: DeserializeOwned>(
    http: &HttpClient,
    path: &str,
    params: Option<&ListAdminParams>,
) -> Result<T> {
    let path = checked(path.to_string())?;
    http.get_with_query(&path, &params.map(list_query).unwrap_or_default())
        .await
}

/// Query parameters of a list call
fn list_query(params: &ListAdminParams) -> Vec<(String, String)> {
    let mut query = build_list_query_params(params);
    query.extend(params.filters.iter().cloned());
    query
}

/// Query parameters of an audit log call. The API names its lists `name[]` and
/// takes the time range as `effective_at[gte]`.
fn audit_log_query(params: &ListAuditLogsParams) -> Result<Vec<(String, String)>> {
    let mut query = Vec::new();
    let mut push = |name: String, value: String| query.push((name, value));
    if let Some(limit) = params.limit {
        push("limit".to_string(), limit.to_string());
    }
    for (name, value) in [("after", &params.after), ("before", &params.before)] {
        if let Some(value) = value {
            push(name.to_string(), value.clone());
        }
    }
    match &params.effective_at {
        None | Some(Value::Null) => {}
        Some(Value::Object(range)) => {
            for (bound, value) in range {
                push(format!("effective_at[{bound}]"), value.to_string());
            }
        }
        Some(_) => {
            return Err(OpenAIError::invalid_request(
                "effective_at must be an object with bounds, such as {\"gte\": 1767225600}",
            ));
        }
    }
    for (name, values) in [
        ("project_ids", &params.project_ids),
        ("event_types", &params.event_types),
        ("actor_ids", &params.actor_ids),
        ("actor_emails", &params.actor_emails),
        ("resource_ids", &params.resource_ids),
    ] {
        for value in values.iter().flatten() {
            push(format!("{name}[]"), value.clone());
        }
    }
    if let Some(tenant_only) = params.tenant_only {
        push("tenant_only".to_string(), tenant_only.to_string());
    }
    Ok(query)
}

/// Generates calls that only send an ID or body and decode the reply
macro_rules! calls {
    ($($(#[$meta:meta])* $verb:ident $name:ident($($id:ident),* $(; $body:ident)?)
        -> $reply:ty = $path:literal;)+) => {$(
        $(#[$meta])*
        pub async fn $name(
            &self,
            $($id: impl AsRef<str>,)*
            $(request: &$body,)?
        ) -> Result<$reply> {
            $(let $id = path_segment($id.as_ref());)*
            calls!(@$verb self, checked(self.path(&format!($path)))? $(, request, $body)?)
        }
    )+};
    (@get $self:ident, $path:expr) => { $self.http().get(&$path).await };
    (@delete $self:ident, $path:expr) => { $self.http().delete(&$path).await };
    (@post $self:ident, $path:expr, $request:ident, $body:ident) => {
        $self.http().post(&$path, $request).await
    };
}

/// Generates list calls with optional parameters
macro_rules! list_calls {
    ($($(#[$meta:meta])* $name:ident($($id:ident)?) -> $reply:ty = $path:literal;)+) => {$(
        $(#[$meta])*
        pub async fn $name(
            &self,
            $($id: impl AsRef<str>,)?
            params: Option<&ListAdminParams>,
        ) -> Result<$reply> {
            $(let $id = path_segment($id.as_ref());)?
            self.list(&self.path(&format!($path)), params).await
        }
    )+};
}

/// Generates usage queries, one for each category
macro_rules! usage_calls {
    ($($(#[$meta:meta])* $name:ident = $category:literal;)+) => {$(
        $(#[$meta])*
        pub async fn $name(
            &self,
            start_time: u64,
            params: Option<&[(&str, &str)]>,
        ) -> Result<UsageResponse> {
            self.get_usage($category, start_time, params).await
        }
    )+};
}

impl AdminApi {
    /// The HTTP client
    const fn http(&self) -> &HttpClient {
        &self.client
    }

    /// Full path of an endpoint
    #[allow(clippy::unused_self)]
    fn path(&self, path: &str) -> String {
        format!("/v1/{path}")
    }

    /// Read a list with optional parameters
    async fn list<T: DeserializeOwned>(
        &self,
        path: &str,
        params: Option<&ListAdminParams>,
    ) -> Result<T> {
        list(&self.client, path, params).await
    }

    /// Settings and resources of one project
    #[must_use]
    pub fn project(&self, project_id: impl AsRef<str>) -> ProjectAdmin<'_> {
        ProjectAdmin {
            http: &self.client,
            project_id: path_segment(project_id.as_ref()),
        }
    }

    /// List audit log events for the organization
    pub async fn list_audit_logs(
        &self,
        params: Option<&ListAuditLogsParams>,
    ) -> Result<AuditLogList> {
        let query = params.map(audit_log_query).transpose()?.unwrap_or_default();
        self.client
            .get_with_query("/v1/organization/audit_logs", &query)
            .await
    }

    list_calls! {
        /// List invitations to the organization, whatever their `status`
        list_invites() -> InviteList = "organization/invites";
        /// List organization members. The filter `emails` finds users by address.
        list_users() -> UserList = "organization/users";
        /// List organization projects. The filter `include_archived` adds archived ones.
        list_projects() -> ProjectList = "organization/projects";
        /// List users in a project
        list_project_users(project_id) -> ProjectUserList
            = "organization/projects/{project_id}/users";
        /// List service accounts in a project
        list_project_service_accounts(project_id) -> ProjectServiceAccountList
            = "organization/projects/{project_id}/service_accounts";
        /// List API keys in a project. The filters are `status` and `owner_project_access`.
        list_project_api_keys(project_id) -> ProjectApiKeyList
            = "organization/projects/{project_id}/api_keys";
        /// List rate limits for a project
        list_project_rate_limits(project_id) -> ProjectRateLimitList
            = "organization/projects/{project_id}/rate_limits";
        /// List organization admin API keys as JSON. [`Self::admin_api_keys`] has them typed.
        list_admin_api_keys() -> AdminResourceList = "organization/admin_api_keys";
    }

    calls! {
        /// Create a new invite
        post create_invite(; CreateInviteRequest) -> Invite = "organization/invites";
        /// Retrieve an invite by ID
        get retrieve_invite(invite_id) -> Invite = "organization/invites/{invite_id}";
        /// Delete an invite by ID
        delete delete_invite(invite_id) -> InviteDeleteResponse
            = "organization/invites/{invite_id}";

        /// Retrieve a user by ID
        get retrieve_user(user_id) -> User = "organization/users/{user_id}";
        /// Change a user's role or metadata
        post update_user(user_id; UpdateUserRequest) -> User = "organization/users/{user_id}";
        /// Remove a user from the organization
        delete delete_user(user_id) -> UserDeleteResponse = "organization/users/{user_id}";

        /// Create a new project
        post create_project(; CreateProjectRequest) -> Project = "organization/projects";
        /// Retrieve a project by ID
        get retrieve_project(project_id) -> Project = "organization/projects/{project_id}";
        /// Update a project
        post update_project(project_id; UpdateProjectRequest) -> Project
            = "organization/projects/{project_id}";

        /// Add a user to a project
        post create_project_user(project_id; CreateProjectUserRequest) -> ProjectUser
            = "organization/projects/{project_id}/users";
        /// Retrieve a user in a project
        get retrieve_project_user(project_id, user_id) -> ProjectUser
            = "organization/projects/{project_id}/users/{user_id}";
        /// Update a user's role in a project
        post update_project_user(project_id, user_id; UpdateProjectUserRequest) -> ProjectUser
            = "organization/projects/{project_id}/users/{user_id}";
        /// Remove a user from a project
        delete delete_project_user(project_id, user_id) -> ProjectUserDeleteResponse
            = "organization/projects/{project_id}/users/{user_id}";

        /// Create a service account in a project
        post create_project_service_account(project_id; CreateProjectServiceAccountRequest)
            -> ProjectServiceAccountCreateResponse
            = "organization/projects/{project_id}/service_accounts";
        /// Retrieve a service account in a project
        get retrieve_project_service_account(project_id, service_account_id)
            -> ProjectServiceAccount
            = "organization/projects/{project_id}/service_accounts/{service_account_id}";
        /// Delete a service account from a project
        delete delete_project_service_account(project_id, service_account_id)
            -> ProjectServiceAccountDeleteResponse
            = "organization/projects/{project_id}/service_accounts/{service_account_id}";

        /// Retrieve an API key in a project
        get retrieve_project_api_key(project_id, api_key_id) -> ProjectApiKey
            = "organization/projects/{project_id}/api_keys/{api_key_id}";
        /// Delete an API key from a project
        delete delete_project_api_key(project_id, api_key_id) -> ProjectApiKeyDeleteResponse
            = "organization/projects/{project_id}/api_keys/{api_key_id}";

        /// Update a rate limit for a project
        post update_project_rate_limit(project_id, rate_limit_id; UpdateProjectRateLimitRequest)
            -> ProjectRateLimit
            = "organization/projects/{project_id}/rate_limits/{rate_limit_id}";

        /// Create an organization admin API key. The secret is returned once.
        post create_admin_api_key(; CreateAdminApiKeyRequest) -> AdminApiKey
            = "organization/admin_api_keys";
        /// Retrieve an organization admin API key.
        get retrieve_admin_api_key(key_id) -> AdminApiKey = "organization/admin_api_keys/{key_id}";
        /// Revoke an organization admin API key.
        delete delete_admin_api_key(key_id) -> Value = "organization/admin_api_keys/{key_id}";

        /// How long the organization's API keys may live
        get api_key_expiry_policy() -> ApiKeyExpiryPolicy = "organization/api_key_expiry_policy";
        /// Retrieve a health alert of the organization
        get retrieve_health_alert(alert_id) -> HealthAlert
            = "organization/health/alerts/{alert_id}";
        /// Retrieve a safety case. Takes a project API key.
        get retrieve_safety_case(case_id) -> SafetyCase = "safety/cases/{case_id}";
        /// Retrieve a safety alert. Takes a project API key.
        get retrieve_safety_alert(alert_id) -> SafetyAlert = "safety/alerts/{alert_id}";
    }

    /// Archive a project
    pub async fn archive_project(&self, project_id: impl AsRef<str>) -> Result<Project> {
        let project_id = path_segment(project_id.as_ref());
        let path = checked(format!("/v1/organization/projects/{project_id}/archive"))?;
        Ok(self.client.request(Method::POST, path).send().await?.data)
    }

    /// Generic GET for an administration resource (useful for newly added fields).
    pub async fn get_admin_resource(
        &self,
        path: &str,
        params: Option<&[(&str, &str)]>,
    ) -> Result<Value> {
        self.client
            .get_with_query(&admin_path(path), &pairs(params))
            .await
    }

    /// Create/update an administration resource with POST.
    pub async fn post_admin_resource(&self, path: &str, body: &Value) -> Result<Value> {
        self.client.post(&admin_path(path), body).await
    }

    /// Delete an administration resource.
    pub async fn delete_admin_resource(&self, path: &str) -> Result<Value> {
        self.client.delete(&admin_path(path)).await
    }

    usage_calls! {
        /// Query completions usage data
        get_completions_usage = "completions";
        /// Query embeddings usage data
        get_embeddings_usage = "embeddings";
        /// Query moderations usage data
        get_moderations_usage = "moderations";
        /// Query images usage data
        get_images_usage = "images";
        /// Query audio speeches usage data
        get_audio_speeches_usage = "audio_speeches";
        /// Query audio transcriptions usage data
        get_audio_transcriptions_usage = "audio_transcriptions";
        /// Query vector stores usage data
        get_vector_stores_usage = "vector_stores";
        /// Query code interpreter sessions usage data
        get_code_interpreter_usage = "code_interpreter_sessions";
        /// Query file-search calls usage data.
        get_file_search_calls_usage = "file_search_calls";
        /// Query web-search calls usage data.
        get_web_search_calls_usage = "web_search_calls";
    }

    /// Query Decisions API usage. Parameters are as for [`Self::get_usage`].
    pub async fn get_decisions_usage(
        &self,
        start_time: u64,
        params: Option<&[(&str, &str)]>,
    ) -> Result<BucketPage<DecisionsUsageResult>> {
        self.query_usage("usage/decisions", start_time, params)
            .await
    }

    /// Query usage data by category, such as `completions`.
    ///
    /// `params` are further query parameters, such as `("bucket_width", "1h")`.
    /// Repeat a name to pass several values, as in `("group_by", "model")`.
    pub async fn get_usage(
        &self,
        category: impl AsRef<str>,
        start_time: u64,
        params: Option<&[(&str, &str)]>,
    ) -> Result<UsageResponse> {
        let category = path_segment(category.as_ref());
        self.query_usage(&format!("usage/{category}"), start_time, params)
            .await
    }

    /// Query costs data as JSON. [`Self::list_costs`] returns it typed.
    pub async fn get_costs(
        &self,
        start_time: u64,
        params: Option<&[(&str, &str)]>,
    ) -> Result<Value> {
        self.query_usage("costs", start_time, params).await
    }

    /// Query costs. Parameters are passed as for [`Self::get_usage`], but costs come only in buckets
    /// of `1d`, and in other groups, such as `line_item`.
    pub async fn list_costs(
        &self,
        start_time: u64,
        params: Option<&[(&str, &str)]>,
    ) -> Result<BucketPage<CostResult>> {
        self.query_usage("costs", start_time, params).await
    }

    /// Query a usage or cost endpoint
    async fn query_usage<T: DeserializeOwned>(
        &self,
        endpoint: &str,
        start_time: u64,
        params: Option<&[(&str, &str)]>,
    ) -> Result<T> {
        let mut query = pairs(params);
        query.insert(0, ("start_time".to_string(), start_time.to_string()));
        let path = checked(format!("/v1/organization/{endpoint}"))?;
        self.client.get_with_query(&path, &query).await
    }
}

/// Own the name and value of each query parameter
fn pairs(params: Option<&[(&str, &str)]>) -> Vec<(String, String)> {
    params
        .unwrap_or_default()
        .iter()
        .map(|(name, value)| ((*name).to_string(), (*value).to_string()))
        .collect()
}

/// Add the version prefix to a path if it has none
fn admin_path(path: &str) -> String {
    let path = path.trim_start_matches('/');
    format!("/v1/{}", path.strip_prefix("v1/").unwrap_or(path))
}

impl<'a> ProjectAdmin<'a> {
    /// The HTTP client
    const fn http(&self) -> &'a HttpClient {
        self.http
    }

    /// Full path of an endpoint of this project
    fn path(&self, path: &str) -> String {
        format!("/v1/organization/projects/{}/{path}", self.project_id)
    }

    /// Full path of a role endpoint, which are outside `/organization`
    fn role_path(&self, path: &str) -> String {
        format!("/v1/projects/{}/{path}", self.project_id)
    }

    calls! {
        /// How long the project's API keys may live
        get api_key_expiry_policy() -> ApiKeyExpiryPolicy = "api_key_expiry_policy";
        /// Retrieve a health alert of the project
        get retrieve_health_alert(alert_id) -> HealthAlert = "health/alerts/{alert_id}";
        /// Change the expiry, scopes or spend limit of an API key
        post update_api_key(api_key_id; UpdateProjectApiKeyRequest) -> ProjectApiKey
            = "api_keys/{api_key_id}";
        /// Change the name or role of a service account
        post update_service_account(service_account_id; UpdateProjectServiceAccountRequest)
            -> ProjectServiceAccount = "service_accounts/{service_account_id}";
        /// Create an API key for a service account. The secret is returned once.
        post create_service_account_api_key(
            service_account_id; CreateServiceAccountApiKeyRequest
        ) -> ServiceAccountApiKey = "service_accounts/{service_account_id}/api_keys";
    }
}

#[cfg(test)]
mod tests;
