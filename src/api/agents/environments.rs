//! Environments created outside a session, their files, and templates

use super::{AgentsApi, idempotency_key};
use crate::api::common::{StandardListParams, build_list_query_params};
use crate::api::rest::endpoints;
use crate::error::Result;
use crate::models::agents::{
    AgentEnvironment, CreateAgentEnvironmentRequest, CreateEnvironmentTemplateRequest,
    EnvironmentFile, EnvironmentTemplate, EnvironmentType, FileInput,
    UpdateEnvironmentTemplateRequest,
};
use crate::models::shapes::{CursorPage, Deleted, Page};
use reqwest::Method;

/// Settings for listing the files of an environment
#[derive(Debug, Clone, Default)]
#[non_exhaustive]
pub struct ListEnvironmentFilesParams {
    /// Only list this absolute workspace directory
    pub path: Option<String>,
    /// Maximum number of files to return
    pub limit: Option<u32>,
    /// Sort order, `asc` or `desc`
    pub order: Option<String>,
    /// The `next` cursor of the previous page. Keep the other settings the same.
    pub page: Option<String>,
}

crate::models::shapes::setters! {
    ListEnvironmentFilesParams {
        with_path(path: into String);
        with_limit(limit: u32);
        with_order(order: into String);
        with_page(page: into String);
    }
}

impl AgentsApi {
    /// List environments. The API returns OpenAI-hosted ones unless told otherwise.
    pub async fn list_environments(
        &self,
        environment_type: Option<&EnvironmentType>,
        params: &StandardListParams,
    ) -> Result<Page<AgentEnvironment>> {
        let mut query = build_list_query_params(params);
        if let Some(kind) = environment_type {
            query.push(("type".to_string(), kind.as_str().to_string()));
        }
        self.rest.get(&["agents", "environments"], query).await
    }

    /// Create an environment.
    ///
    /// Repeating the same request with the same idempotency key within 24 hours
    /// returns the first environment instead of creating another. Without a key the
    /// client's retry policy doesn't apply.
    pub async fn create_environment(
        &self,
        request: &CreateAgentEnvironmentRequest,
        idempotency: Option<&str>,
    ) -> Result<AgentEnvironment> {
        let call = self
            .rest
            .request(Method::POST, &["agents", "environments"])?
            .json(request)?;
        Ok(idempotency_key(call, idempotency)?.send().await?.data)
    }

    /// List the files of an environment
    pub async fn list_environment_files(
        &self,
        environment_id: &str,
        params: &ListEnvironmentFilesParams,
    ) -> Result<CursorPage<EnvironmentFile>> {
        let limit = params.limit.map(|limit| limit.to_string());
        let query = [
            ("path", params.path.as_ref()),
            ("limit", limit.as_ref()),
            ("order", params.order.as_ref()),
            ("page", params.page.as_ref()),
        ]
        .into_iter()
        .filter_map(|(name, value)| Some((name.to_string(), value?.clone())))
        .collect();
        self.rest
            .get(&["agents", "environments", environment_id, "files"], query)
            .await
    }
}

endpoints! { AgentsApi {
    /// Retrieve an environment
    get retrieve_environment(environment_id) -> AgentEnvironment =
        ["agents", "environments", environment_id];
    /// Put a file into an environment
    post create_environment_file(environment_id; FileInput) -> EnvironmentFile =
        ["agents", "environments", environment_id, "files"];
    /// List environment templates
    list list_environment_templates() -> Page<EnvironmentTemplate> =
        ["agents", "environments", "templates"];
    /// Create an environment template
    post create_environment_template(; CreateEnvironmentTemplateRequest) -> EnvironmentTemplate =
        ["agents", "environments", "templates"];
    /// Retrieve an environment template
    get retrieve_environment_template(template_id) -> EnvironmentTemplate =
        ["agents", "environments", "templates", template_id];
    /// Update an environment template. Fields that aren't set stay as they are.
    post update_environment_template(template_id; UpdateEnvironmentTemplateRequest) ->
        EnvironmentTemplate = ["agents", "environments", "templates", template_id];
    /// Delete an environment template
    delete delete_environment_template(template_id) -> Deleted =
        ["agents", "environments", "templates", template_id];
} }
