//! # Skills API Models
//!
//! Data structures for the OpenAI Skills API, which allows you to create,
//! manage, and version reusable skills.
//!
//! ## Endpoints
//!
//! - `POST   /v1/skills`                                  - Create a skill
//! - `GET    /v1/skills/{id}`                              - Retrieve a skill
//! - `GET    /v1/skills/{id}/content`                      - Download a skill as a zip bundle
//! - `POST   /v1/skills/{id}`                              - Set the default version
//! - `DELETE /v1/skills/{id}`                               - Delete a skill
//! - `GET    /v1/skills`                                   - List skills
//! - `POST   /v1/skills/{id}/versions`                     - Create a version
//! - `GET    /v1/skills/{id}/versions/{version}`           - Retrieve a version
//! - `GET    /v1/skills/{id}/versions/{version}/content`   - Download a version as a zip bundle
//! - `DELETE /v1/skills/{id}/versions/{version}`           - Delete a version
//! - `GET    /v1/skills/{id}/versions`                     - List versions

use crate::error::{OpenAIError, Result};
use crate::models::shapes::Unmodeled;
use crate::{De, Ser};
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};

/// A skill object.
#[derive(Debug, Clone, Ser, De)]
pub struct Skill {
    /// Unique identifier for the skill.
    pub id: String,

    /// Object type, always `"skill"`.
    pub object: String,

    /// Unix timestamp (in seconds) of when the skill was created.
    pub created_at: u64,

    /// The name of the skill.
    pub name: String,

    /// The description of the skill.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,

    /// The version used when none is named.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default_version: Option<String>,

    /// The newest version.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub latest_version: Option<String>,

    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

/// One file of a skill.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillFile {
    /// Path inside the skill, with `/` between the parts and one top-level folder
    /// for all files, such as `csv-report/SKILL.md`.
    pub path: String,

    /// Content of the file.
    pub content: Vec<u8>,
}

impl SkillFile {
    /// Describe a file by its path inside the skill and its content.
    #[must_use]
    pub fn new(path: impl Into<String>, content: impl Into<Vec<u8>>) -> Self {
        Self {
            path: path.into(),
            content: content.into(),
        }
    }
}

/// The files of a skill or a skill version, one of which is its `SKILL.md`.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum SkillUpload {
    /// Separate files
    Files(Vec<SkillFile>),
    /// One zip bundle
    Zip(Vec<u8>),
}

impl SkillUpload {
    /// Upload separate files.
    #[must_use]
    pub fn files(files: impl IntoIterator<Item = SkillFile>) -> Self {
        Self::Files(files.into_iter().collect())
    }

    /// Upload the bytes of a zip bundle.
    #[must_use]
    pub fn zip(bundle: impl Into<Vec<u8>>) -> Self {
        Self::Zip(bundle.into())
    }

    /// Read every file below a directory, hidden ones included. The directory's own
    /// name becomes the skill's top-level folder. Symbolic links are left out.
    ///
    /// # Errors
    ///
    /// Returns an error if the directory can't be read or a name isn't valid UTF-8.
    pub async fn from_dir(directory: impl AsRef<Path>) -> Result<Self> {
        let given = directory.as_ref();
        let failed = |path: &Path, error: std::io::Error| {
            OpenAIError::FileError(format!("Failed to read {}: {error}", path.display()))
        };
        // "." and "skills/.." have a name only once they are resolved. A link keeps its own.
        let root = tokio::fs::canonicalize(given)
            .await
            .map_err(|error| failed(given, error))?;
        let named = given.file_name().map_or(root.as_path(), |_| given);
        let mut files = Vec::new();
        let mut pending: Vec<(PathBuf, String)> = vec![(root.clone(), utf8_name(named)?)];
        while let Some((directory, prefix)) = pending.pop() {
            let mut entries = tokio::fs::read_dir(&directory)
                .await
                .map_err(|error| failed(&directory, error))?;
            while let Some(entry) = entries
                .next_entry()
                .await
                .map_err(|error| failed(&directory, error))?
            {
                let path = entry.path();
                let kind = entry
                    .file_type()
                    .await
                    .map_err(|error| failed(&path, error))?;
                let name = format!("{prefix}/{}", utf8_name(&path)?);
                if kind.is_dir() {
                    pending.push((path, name));
                } else if kind.is_file() {
                    let content = crate::helpers::read_bytes(&path).await?;
                    files.push(SkillFile::new(name, content));
                }
            }
        }
        files.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(Self::Files(files))
    }
}

/// Last part of a path as text
fn utf8_name(path: &Path) -> Result<String> {
    path.file_name()
        .and_then(|name| name.to_str())
        .map(str::to_owned)
        .ok_or_else(|| OpenAIError::FileError(format!("Invalid file name: {}", path.display())))
}

/// Request body for updating an existing skill. Only its default version can change.
#[derive(Debug, Clone, Ser, De)]
pub struct UpdateSkillRequest {
    /// The version number to use when none is named.
    pub default_version: String,
}

impl UpdateSkillRequest {
    /// Make a version the default.
    #[must_use]
    pub fn new(default_version: impl Into<String>) -> Self {
        Self {
            default_version: default_version.into(),
        }
    }
}

/// Response returned when a skill or a skill version is deleted.
#[derive(Debug, Clone, Ser, De)]
pub struct SkillDeleteResponse {
    /// The ID of the deleted resource.
    pub id: String,

    /// Object type, `"skill.deleted"` or `"skill.version.deleted"`.
    pub object: String,

    /// Whether it was successfully deleted.
    pub deleted: bool,

    /// The number of the deleted version, if a version was deleted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
}

/// A paginated list of skills.
#[derive(Debug, Clone, Ser, De)]
pub struct SkillList {
    /// Object type, always `"list"`.
    pub object: String,

    /// The list of skill objects.
    pub data: Vec<Skill>,

    /// The ID of the first skill in the list.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub first_id: Option<String>,

    /// The ID of the last skill in the list.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_id: Option<String>,

    /// Whether there are more skills available beyond this page.
    pub has_more: bool,
}

/// A version of a skill.
#[derive(Debug, Clone, Ser, De)]
pub struct SkillVersion {
    /// Unique identifier for the version.
    pub id: String,

    /// Object type, always `"skill.version"`.
    pub object: String,

    /// The ID of the skill this version belongs to.
    pub skill_id: String,

    /// Unix timestamp (in seconds) of when the version was created.
    pub created_at: u64,

    /// The number of this version, which the version endpoints take.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,

    /// The name of the skill in this version.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,

    /// The description of the skill in this version.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,

    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

/// A paginated list of skill versions.
#[derive(Debug, Clone, Ser, De)]
pub struct SkillVersionList {
    /// Object type, always `"list"`.
    pub object: String,

    /// The list of skill version objects.
    pub data: Vec<SkillVersion>,

    /// The ID of the first version in the list.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub first_id: Option<String>,

    /// The ID of the last version in the list.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_id: Option<String>,

    /// Whether there are more versions available beyond this page.
    pub has_more: bool,
}

/// Defines the pagination settings of a list
macro_rules! list_params {
    ($(#[$meta:meta])* $name:ident) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Default, Ser, De)]
        pub struct $name {
            /// Maximum number of entries to return.
            #[serde(skip_serializing_if = "Option::is_none")]
            pub limit: Option<u32>,

            /// Sort order (`"asc"` or `"desc"`).
            #[serde(skip_serializing_if = "Option::is_none")]
            pub order: Option<String>,

            /// Cursor for forward pagination; return results after this ID.
            #[serde(skip_serializing_if = "Option::is_none")]
            pub after: Option<String>,

            /// Cursor for backward pagination. The API doesn't document it.
            #[serde(skip_serializing_if = "Option::is_none")]
            pub before: Option<String>,
        }
    };
}

list_params! {
    /// Query parameters for listing skills.
    ListSkillsParams
}

list_params! {
    /// Query parameters for listing skill versions.
    ListSkillVersionsParams
}
