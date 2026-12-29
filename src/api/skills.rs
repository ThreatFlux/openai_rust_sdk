//! # Skills API
//!
//! Client for the OpenAI Skills API, which allows you to create, manage,
//! and version reusable skills. A skill is a folder with a `SKILL.md`, uploaded as
//! separate files or as one zip bundle.
//!
//! ```rust,no_run
//! use openai_rust_sdk::SkillsApi;
//! use openai_rust_sdk::api::common::ApiClientConstructors;
//! use openai_rust_sdk::models::skills::SkillUpload;
//!
//! # async fn run() -> openai_rust_sdk::Result<()> {
//! let api = SkillsApi::new("your-api-key")?;
//! let upload = SkillUpload::from_dir("skills/csv-report").await?;
//! let skill = api.create_skill(upload).await?;
//! println!("{} {:?}", skill.id, skill.default_version);
//! # Ok(())
//! # }
//! ```

use crate::api::base::HttpClient;
use crate::api::common::ApiClientConstructors;
use crate::api::rest::path;
use crate::api::shared_utilities::FormBuilder;
use crate::error::{OpenAIError, Result};
use crate::models::skills::{
    ListSkillVersionsParams, ListSkillsParams, Skill, SkillDeleteResponse, SkillList, SkillUpload,
    SkillVersion, SkillVersionList, UpdateSkillRequest,
};
use reqwest::multipart::Form;

/// Skills API client for managing reusable skills and their versions
pub struct SkillsApi {
    /// Shared HTTP client for making requests
    client: HttpClient,
}

impl ApiClientConstructors for SkillsApi {
    fn from_http_client(http_client: HttpClient) -> Self {
        Self {
            client: http_client,
        }
    }
}

/// Build query parameters from optional list fields
fn build_list_params(
    limit: Option<u32>,
    order: Option<&str>,
    after: Option<&str>,
    before: Option<&str>,
) -> Vec<(String, String)> {
    let mut params = Vec::new();
    if let Some(l) = limit {
        params.push(("limit".to_string(), l.to_string()));
    }
    if let Some(o) = order {
        params.push(("order".to_string(), o.to_string()));
    }
    if let Some(a) = after {
        params.push(("after".to_string(), a.to_string()));
    }
    if let Some(b) = before {
        params.push(("before".to_string(), b.to_string()));
    }
    params
}

/// Build the upload form of a skill or a version
fn upload_form(upload: SkillUpload) -> Result<Form> {
    match upload {
        SkillUpload::Zip(bundle) => FormBuilder::add_generic_file_part(
            Form::new(),
            "files".to_string(),
            bundle,
            "skill.zip".to_string(),
            "application/zip",
        ),
        SkillUpload::Files(files) if files.is_empty() => Err(OpenAIError::invalid_request(
            "A skill needs at least a SKILL.md file",
        )),
        SkillUpload::Files(files) => files.into_iter().try_fold(Form::new(), |form, file| {
            FormBuilder::add_generic_file_part(
                form,
                "files[]".to_string(),
                file.content,
                file.path,
                "application/octet-stream",
            )
        }),
    }
}

impl SkillsApi {
    /// Create a new skill from its files
    pub async fn create_skill(&self, upload: SkillUpload) -> Result<Skill> {
        self.client
            .post_multipart("/v1/skills", upload_form(upload)?)
            .await
    }

    /// Retrieve a skill by ID
    pub async fn retrieve_skill(&self, skill_id: impl AsRef<str>) -> Result<Skill> {
        let path = path(&["skills", skill_id.as_ref()])?;
        self.client.get(&path).await
    }

    /// Download a skill's default version as the bytes of a zip bundle
    pub async fn retrieve_skill_content(&self, skill_id: impl AsRef<str>) -> Result<Vec<u8>> {
        let path = path(&["skills", skill_id.as_ref(), "content"])?;
        self.client.get_bytes(&path).await
    }

    /// Choose the default version of a skill
    pub async fn update_skill(
        &self,
        skill_id: impl AsRef<str>,
        request: &UpdateSkillRequest,
    ) -> Result<Skill> {
        let path = path(&["skills", skill_id.as_ref()])?;
        self.client.post(&path, request).await
    }

    /// Delete a skill by ID
    pub async fn delete_skill(&self, skill_id: impl AsRef<str>) -> Result<SkillDeleteResponse> {
        let path = path(&["skills", skill_id.as_ref()])?;
        self.client.delete(&path).await
    }

    /// List skills with optional pagination parameters
    pub async fn list_skills(&self, params: Option<&ListSkillsParams>) -> Result<SkillList> {
        match params {
            Some(p) => {
                let query = build_list_params(
                    p.limit,
                    p.order.as_deref(),
                    p.after.as_deref(),
                    p.before.as_deref(),
                );
                self.client.get_with_query("/v1/skills", &query).await
            }
            None => self.client.get("/v1/skills").await,
        }
    }

    /// Create a new version of a skill from its files, and make it the default if
    /// `default` is set
    pub async fn create_skill_version(
        &self,
        skill_id: impl AsRef<str>,
        upload: SkillUpload,
        default: bool,
    ) -> Result<SkillVersion> {
        let path = path(&["skills", skill_id.as_ref(), "versions"])?;
        let mut form = upload_form(upload)?;
        if default {
            form = form.text("default", "true");
        }
        self.client.post_multipart(&path, form).await
    }

    /// Retrieve a specific version of a skill by its version number
    pub async fn retrieve_skill_version(
        &self,
        skill_id: impl AsRef<str>,
        version: impl AsRef<str>,
    ) -> Result<SkillVersion> {
        let path = path(&["skills", skill_id.as_ref(), "versions", version.as_ref()])?;
        self.client.get(&path).await
    }

    /// Download a specific skill version as the bytes of a zip bundle
    pub async fn retrieve_skill_version_content(
        &self,
        skill_id: impl AsRef<str>,
        version: impl AsRef<str>,
    ) -> Result<Vec<u8>> {
        let path = path(&[
            "skills",
            skill_id.as_ref(),
            "versions",
            version.as_ref(),
            "content",
        ])?;
        self.client.get_bytes(&path).await
    }

    /// Delete a specific version of a skill
    pub async fn delete_skill_version(
        &self,
        skill_id: impl AsRef<str>,
        version: impl AsRef<str>,
    ) -> Result<SkillDeleteResponse> {
        let path = path(&["skills", skill_id.as_ref(), "versions", version.as_ref()])?;
        self.client.delete(&path).await
    }

    /// List versions for a skill with optional pagination parameters
    pub async fn list_skill_versions(
        &self,
        skill_id: impl AsRef<str>,
        params: Option<&ListSkillVersionsParams>,
    ) -> Result<SkillVersionList> {
        let path = path(&["skills", skill_id.as_ref(), "versions"])?;
        match params {
            Some(p) => {
                let query = build_list_params(
                    p.limit,
                    p.order.as_deref(),
                    p.after.as_deref(),
                    p.before.as_deref(),
                );
                self.client.get_with_query(&path, &query).await
            }
            None => self.client.get(&path).await,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_skills_api_creation() {
        let api = SkillsApi::new("test-key").unwrap();
        assert_eq!(api.client.base_url(), "https://api.openai.com");
    }

    #[test]
    fn test_skills_api_creation_with_base_url() {
        let api = SkillsApi::new_with_base_url("test-key", "https://custom.api.com").unwrap();
        assert_eq!(api.client.base_url(), "https://custom.api.com");
    }

    #[test]
    fn test_skills_api_empty_key_fails() {
        let result = SkillsApi::new("");
        assert!(result.is_err());
    }

    #[test]
    fn test_build_list_params_all() {
        let params = build_list_params(Some(20), Some("asc"), Some("a1"), Some("b2"));
        assert_eq!(params.len(), 4);
        assert_eq!(params[0].1, "20");
        assert_eq!(params[1].1, "asc");
        assert_eq!(params[2].1, "a1");
        assert_eq!(params[3].1, "b2");
    }

    #[test]
    fn test_build_list_params_empty() {
        let params = build_list_params(None, None, None, None);
        assert_eq!(params.len(), 0);
    }

    #[test]
    fn test_skill_deserialization() {
        let json = r#"{
            "id": "skill-123",
            "object": "skill",
            "created_at": 1700000000,
            "name": "my-skill"
        }"#;
        let skill: Skill = serde_json::from_str(json).unwrap();
        assert_eq!(skill.id, "skill-123");
        assert_eq!(skill.name, "my-skill");
        assert!(skill.description.is_none());
        assert!(skill.latest_version.is_none());
    }

    #[test]
    fn test_skill_delete_response() {
        let json = r#"{"id": "skill-123", "object": "skill.deleted", "deleted": true}"#;
        let resp: SkillDeleteResponse = serde_json::from_str(json).unwrap();
        assert!(resp.deleted);
        assert_eq!(resp.id, "skill-123");
    }

    #[test]
    fn test_skill_version_deserialization() {
        let json = r#"{
            "id": "ver-1",
            "object": "skill.version",
            "skill_id": "skill-123",
            "created_at": 1700000000
        }"#;
        let ver: SkillVersion = serde_json::from_str(json).unwrap();
        assert_eq!(ver.id, "ver-1");
        assert_eq!(ver.skill_id, "skill-123");
    }

    #[test]
    fn test_skill_list_deserialization() {
        let json = r#"{"object": "list", "data": [], "has_more": false}"#;
        let list: SkillList = serde_json::from_str(json).unwrap();
        assert!(list.data.is_empty());
        assert!(!list.has_more);
    }

    #[test]
    fn test_skill_version_list_deserialization() {
        let json = r#"{"object": "list", "data": [], "has_more": true, "first_id": "v1", "last_id": "v5"}"#;
        let list: SkillVersionList = serde_json::from_str(json).unwrap();
        assert!(list.has_more);
        assert_eq!(list.first_id, Some("v1".to_string()));
        assert_eq!(list.last_id, Some("v5".to_string()));
    }
}
