//! # Container Management API
//!
//! Client for the containers that the Code Interpreter tool runs in, and for the
//! files in them. The API has no endpoint to run code directly: pass the container's
//! ID to the `code_interpreter` tool of a Responses request.

#[allow(deprecated)]
use crate::models::containers::{CodeExecutionRequest, CodeExecutionResult};
use crate::models::containers::{
    Container, ContainerConfig, ContainerFileMetadata, ContainerFileMetadataList, ContainerList,
    ListContainersParams,
};
use crate::{
    api::{
        base::HttpClient,
        common::{ApiClientConstructors, StandardListParams, build_list_query_params},
        rest::file_name,
        shared_utilities::FormBuilder,
    },
    constants::endpoints,
    error::{OpenAIError, Result},
};
use reqwest::Method;
use reqwest::multipart::Form;
use serde::de::IgnoredAny;
use serde_json::json;
use std::path::Path;

/// Container Management API client
pub struct ContainersApi {
    /// Shared HTTP client for making requests
    client: HttpClient,
}

impl ApiClientConstructors for ContainersApi {
    fn from_http_client(http_client: HttpClient) -> Self {
        Self {
            client: http_client,
        }
    }
}

impl ContainersApi {
    /// Create a new container explicitly
    pub async fn create_container(&self, config: ContainerConfig) -> Result<Container> {
        self.client.post("/v1/containers", &config).await
    }

    /// Get container details
    pub async fn get_container(&self, container_id: &str) -> Result<Container> {
        validate_resource_id(container_id)?;
        self.client
            .get(&endpoints::containers::by_id(container_id))
            .await
    }

    /// List one page of containers, 20 by default
    pub async fn list_containers(
        &self,
        params: Option<ListContainersParams>,
    ) -> Result<ContainerList> {
        let params = params.unwrap_or_default();
        let query: Vec<_> = [
            ("limit", params.limit.map(|limit| limit.to_string())),
            ("order", params.order),
            ("after", params.after),
            ("name", params.name),
        ]
        .into_iter()
        .filter_map(|(name, value)| Some((name.to_string(), value?)))
        .collect();
        self.client.get_with_query("/v1/containers", &query).await
    }

    /// Update container metadata
    #[deprecated(
        since = "4.0.0",
        note = "the API can't change a container; create a new one with create_container"
    )]
    pub async fn update_container(
        &self,
        container_id: &str,
        metadata: serde_json::Value,
    ) -> Result<Container> {
        validate_resource_id(container_id)?;
        let request = self
            .client
            .request(Method::PATCH, endpoints::containers::by_id(container_id))
            .json(&json!({ "metadata": metadata }))?;
        Ok(request.send().await?.data)
    }

    /// Upload a file to a container
    pub async fn upload_file(
        &self,
        container_id: &str,
        file_path: &Path,
    ) -> Result<ContainerFileMetadata> {
        let content = crate::helpers::read_bytes(file_path).await?;
        self.upload_file_content(container_id, file_name(file_path)?, content)
            .await
    }

    /// Upload file content directly
    pub async fn upload_file_content(
        &self,
        container_id: &str,
        file_name: &str,
        content: Vec<u8>,
    ) -> Result<ContainerFileMetadata> {
        validate_resource_id(container_id)?;
        let form = FormBuilder::add_generic_file_part(
            Form::new(),
            "file".to_string(),
            content,
            file_name.to_string(),
            "application/octet-stream",
        )?;
        self.client
            .post_multipart(&endpoints::containers::files(container_id), form)
            .await
    }

    /// Copy a file that was uploaded with the Files API into a container
    pub async fn add_file(
        &self,
        container_id: &str,
        file_id: &str,
    ) -> Result<ContainerFileMetadata> {
        validate_resource_id(container_id)?;
        self.client
            .post(
                &endpoints::containers::files(container_id),
                &json!({ "file_id": file_id }),
            )
            .await
    }

    /// List files in a container
    pub async fn list_files(&self, container_id: &str) -> Result<ContainerFileMetadataList> {
        self.list_files_with_params(container_id, &StandardListParams::default())
            .await
    }

    /// Retrieve the metadata of a file in a container.
    pub async fn retrieve_file(
        &self,
        container_id: &str,
        file_id: &str,
    ) -> Result<ContainerFileMetadata> {
        validate_resource_id(container_id)?;
        validate_resource_id(file_id)?;
        self.client
            .get(&endpoints::containers::file_by_id(container_id, file_id))
            .await
    }

    /// List files in a container with cursor pagination.
    ///
    /// The official endpoint supports `after`, `limit`, and `order`; `before`
    /// is rejected rather than being sent as an unsupported query option.
    pub async fn list_files_with_params(
        &self,
        container_id: &str,
        params: &StandardListParams,
    ) -> Result<ContainerFileMetadataList> {
        validate_resource_id(container_id)?;
        validate_file_list_params(params)?;
        self.client
            .get_with_query(
                &endpoints::containers::files(container_id),
                &build_list_query_params(params),
            )
            .await
    }

    /// Download a file from a container
    pub async fn download_file(&self, container_id: &str, file_id: &str) -> Result<Vec<u8>> {
        validate_resource_id(container_id)?;
        validate_resource_id(file_id)?;
        self.client
            .get_bytes(&endpoints::containers::file_content(container_id, file_id))
            .await
    }

    /// Download a file and save it to disk
    pub async fn download_file_to_path(
        &self,
        container_id: &str,
        file_id: &str,
        output_path: &Path,
    ) -> Result<()> {
        let content = self.download_file(container_id, file_id).await?;

        crate::helpers::write_bytes(output_path, &content).await?;

        Ok(())
    }

    /// Delete a file from a container
    pub async fn delete_file(&self, container_id: &str, file_id: &str) -> Result<()> {
        validate_resource_id(container_id)?;
        validate_resource_id(file_id)?;
        let path = endpoints::containers::file_by_id(container_id, file_id);
        self.delete(&path, file_id).await
    }

    /// Execute Python code in a container
    #[deprecated(
        since = "4.0.0",
        note = "the API has no such endpoint; use the code_interpreter tool with ResponsesApiV2"
    )]
    #[allow(deprecated)]
    pub async fn execute_code(
        &self,
        container_id: &str,
        code: &str,
    ) -> Result<CodeExecutionResult> {
        self.execute(container_id, code, None).await
    }

    /// Execute code with timeout
    #[deprecated(
        since = "4.0.0",
        note = "the API has no such endpoint; use the code_interpreter tool with ResponsesApiV2"
    )]
    #[allow(deprecated)]
    pub async fn execute_code_with_timeout(
        &self,
        container_id: &str,
        code: &str,
        timeout_ms: u32,
    ) -> Result<CodeExecutionResult> {
        self.execute(container_id, code, Some(timeout_ms)).await
    }

    /// Send a code execution request to a compatible server
    #[allow(deprecated)]
    async fn execute(
        &self,
        container_id: &str,
        code: &str,
        timeout_ms: Option<u32>,
    ) -> Result<CodeExecutionResult> {
        validate_resource_id(container_id)?;
        let request = CodeExecutionRequest {
            code: code.to_string(),
            timeout_ms,
            include_output: Some(true),
        };
        self.client
            .post(&endpoints::containers::execute(container_id), &request)
            .await
    }

    /// Delete a container
    pub async fn delete_container(&self, container_id: &str) -> Result<()> {
        validate_resource_id(container_id)?;
        let path = endpoints::containers::by_id(container_id);
        self.delete(&path, container_id).await
    }

    /// Delete an item. An answer that says it wasn't deleted is an error.
    async fn delete(&self, path: &str, id: &str) -> Result<()> {
        let reply: serde_json::Value = self.client.delete(path).await?;
        if reply.get("deleted") == Some(&serde_json::Value::Bool(false)) {
            return Err(OpenAIError::ApiError {
                status: 200,
                message: format!("{id} wasn't deleted"),
            });
        }
        Ok(())
    }

    /// Keep a container alive by updating its last activity
    #[deprecated(
        since = "4.0.0",
        note = "the API has no such endpoint; set expires_after in ContainerConfig, which counts from the last activity"
    )]
    pub async fn keep_alive(&self, container_id: &str) -> Result<()> {
        validate_resource_id(container_id)?;
        self.client
            .request(
                Method::POST,
                endpoints::containers::keep_alive(container_id),
            )
            .send::<IgnoredAny>()
            .await
            .map(drop)
    }
}

/// Reject identifiers that can change the request path or query.
fn validate_resource_id(value: &str) -> Result<()> {
    if value.is_empty()
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
    {
        return Err(OpenAIError::invalid_request(
            "Invalid container or file identifier",
        ));
    }
    Ok(())
}

/// Enforce only the documented container-file pagination controls.
fn validate_file_list_params(params: &StandardListParams) -> Result<()> {
    if params.before.is_some() {
        return Err(OpenAIError::invalid_request(
            "Container file listing does not support before",
        ));
    }
    if params
        .limit
        .is_some_and(|limit| !(1..=100).contains(&limit))
    {
        return Err(OpenAIError::invalid_request(
            "Container file limit must be between 1 and 100",
        ));
    }
    if params
        .order
        .as_deref()
        .is_some_and(|order| !matches!(order, "asc" | "desc"))
    {
        return Err(OpenAIError::invalid_request(
            "Container file order must be asc or desc",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_container_api_creation() {
        use crate::api::common::ApiClientConstructors;
        let api = ContainersApi::new("test_key").unwrap();
        assert_eq!(api.client.base_url(), "https://api.openai.com");
    }
}
