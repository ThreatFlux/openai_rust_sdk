//! # Container Models
//!
//! Data structures for container management and code execution

mod file_metadata;
pub use file_metadata::{ContainerFileMetadata, ContainerFileMetadataList};

use crate::models::shapes::{Page, Secret, Unmodeled, setters, string_enum};
use crate::{De, Ser};
use base64::Engine as _;
use serde_json::{Map, Value};
use std::collections::HashMap;

/// Creates a container.
///
/// ```rust
/// use openai_rust_sdk::models::containers::{
///     ContainerConfig, ContainerMemoryLimit, ContainerNetworkPolicy,
/// };
///
/// let config = ContainerConfig::new("analysis")
///     .with_memory_limit(ContainerMemoryLimit::FourGb)
///     .with_expires_after_minutes(20)
///     .with_network_policy(ContainerNetworkPolicy::allowlist(["pypi.org"]));
/// ```
#[derive(Debug, Clone, Ser, De)]
#[non_exhaustive]
pub struct ContainerConfig {
    /// Name of the container
    pub name: String,

    /// IDs of uploaded files to copy into the container
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file_ids: Option<Vec<String>>,

    /// How long the container lives without activity
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_after: Option<ContainerExpiration>,

    /// Skills to make available
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skills: Option<Vec<ContainerSkill>>,

    /// Memory limit. The API defaults to 1 GB.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub memory_limit: Option<ContainerMemoryLimit>,

    /// Outbound network access
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub network_policy: Option<ContainerNetworkPolicy>,
}

impl ContainerConfig {
    /// Configure a container with this name
    #[must_use]
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            file_ids: None,
            expires_after: None,
            skills: None,
            memory_limit: None,
            network_policy: None,
        }
    }

    /// Let the container expire after this many minutes without activity
    #[must_use]
    pub fn with_expires_after_minutes(self, minutes: u32) -> Self {
        self.with_expires_after(ContainerExpiration::minutes(minutes))
    }
}

setters! {
    ContainerConfig {
        with_file_ids(file_ids: Vec<String>);
        with_expires_after(expires_after: ContainerExpiration);
        with_skills(skills: Vec<ContainerSkill>);
        with_memory_limit(memory_limit: ContainerMemoryLimit);
        with_network_policy(network_policy: ContainerNetworkPolicy);
    }
}

/// How long a container lives without activity
#[derive(Debug, Clone, PartialEq, Eq, Ser, De)]
pub struct ContainerExpiration {
    /// Start of the countdown, always `last_active_at`
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anchor: Option<String>,

    /// Minutes until the container expires
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub minutes: Option<u32>,
}

impl ContainerExpiration {
    /// Expire after this many minutes without activity
    #[must_use]
    pub fn minutes(minutes: u32) -> Self {
        Self {
            anchor: Some("last_active_at".to_string()),
            minutes: Some(minutes),
        }
    }
}

string_enum! {
    /// Memory limit of a container
    pub enum ContainerMemoryLimit {
        /// 1 GB
        OneGb = "1g",
        /// 4 GB
        FourGb = "4g",
        /// 16 GB
        SixteenGb = "16g",
        /// 64 GB
        SixtyFourGb = "64g",
    }
}

/// Outbound network access of a container
#[derive(Debug, Clone, Ser, De)]
#[serde(tag = "type", rename_all = "snake_case")]
#[non_exhaustive]
pub enum ContainerNetworkPolicy {
    /// No outbound access
    Disabled,
    /// Access to the listed domains only
    Allowlist {
        /// Domains the container may reach
        #[serde(default)]
        allowed_domains: Vec<String>,
        /// Secrets to add to requests to these domains. Replies leave them out.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        domain_secrets: Option<Vec<ContainerDomainSecret>>,
    },
    /// A policy this SDK doesn't model, as received
    #[serde(untagged)]
    Other(Unmodeled<Value>),
}

impl ContainerNetworkPolicy {
    /// Allow access to these domains only
    #[must_use]
    pub fn allowlist<D: Into<String>>(domains: impl IntoIterator<Item = D>) -> Self {
        Self::Allowlist {
            allowed_domains: domains.into_iter().map(Into::into).collect(),
            domain_secrets: None,
        }
    }
}

/// A secret that is added to requests to one domain
#[derive(Debug, Clone, Ser, De)]
#[non_exhaustive]
pub struct ContainerDomainSecret {
    /// Domain that receives the secret
    pub domain: String,
    /// Name of the secret inside the container
    pub name: String,
    /// The secret itself
    pub value: Secret,
}

impl ContainerDomainSecret {
    /// Add a secret for a domain
    #[must_use]
    pub fn new(
        domain: impl Into<String>,
        name: impl Into<String>,
        value: impl Into<Secret>,
    ) -> Self {
        Self {
            domain: domain.into(),
            name: name.into(),
            value: value.into(),
        }
    }
}

/// A skill to make available in a container
#[derive(Debug, Clone, Ser, De)]
#[serde(tag = "type", rename_all = "snake_case")]
#[non_exhaustive]
pub enum ContainerSkill {
    /// A skill created with the Skills API
    SkillReference {
        /// ID of the skill
        skill_id: String,
        /// Version number or `latest`. The skill's default version if absent.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        version: Option<String>,
    },
    /// A skill sent with the request
    Inline {
        /// Name of the skill
        name: String,
        /// What the skill does
        description: String,
        /// The skill as a zip bundle
        source: InlineSkillSource,
    },
}

impl ContainerSkill {
    /// Use the default version of a skill
    #[must_use]
    pub fn reference(skill_id: impl Into<String>) -> Self {
        Self::SkillReference {
            skill_id: skill_id.into(),
            version: None,
        }
    }

    /// Use one version of a skill
    #[must_use]
    pub fn reference_version(skill_id: impl Into<String>, version: impl Into<String>) -> Self {
        Self::SkillReference {
            skill_id: skill_id.into(),
            version: Some(version.into()),
        }
    }

    /// Send a skill as zip bytes
    #[must_use]
    pub fn inline_zip(
        name: impl Into<String>,
        description: impl Into<String>,
        zip: impl AsRef<[u8]>,
    ) -> Self {
        Self::Inline {
            name: name.into(),
            description: description.into(),
            source: InlineSkillSource {
                type_field: "base64".to_string(),
                media_type: "application/zip".to_string(),
                data: base64::engine::general_purpose::STANDARD.encode(zip),
            },
        }
    }
}

/// A zip bundle sent as base64
#[derive(Debug, Clone, Ser, De)]
pub struct InlineSkillSource {
    /// Encoding, always `base64`
    #[serde(rename = "type")]
    pub type_field: String,
    /// Media type, always `application/zip`
    pub media_type: String,
    /// The encoded bundle
    pub data: String,
}

/// Container instance
#[derive(Debug, Clone, Ser, De)]
pub struct Container {
    /// Unique container ID
    pub id: String,

    /// Object type, always `container`
    pub object: String,

    /// Container name
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,

    /// Container status
    pub status: ContainerStatus,

    /// Creation timestamp
    pub created_at: u64,

    /// Last activity timestamp
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_active_at: Option<u64>,

    /// How long the container lives without activity
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_after: Option<ContainerExpiration>,

    /// Memory limit
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub memory_limit: Option<ContainerMemoryLimit>,

    /// Outbound network access
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub network_policy: Option<ContainerNetworkPolicy>,

    /// Fields this SDK doesn't model
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

string_enum! {
    /// Container status. The API doesn't publish a closed list of values.
    pub enum ContainerStatus {
        /// Ready for use
        Running = "running",
        /// Ready for use
        Active = "active",
        /// Expired after a time without activity
        Expired = "expired",
        /// Deleted
        Deleted = "deleted",
    }
}

/// Old name of [`ContainerFileMetadata`]
#[deprecated(since = "4.0.0", note = "use ContainerFileMetadata")]
pub type ContainerFile = ContainerFileMetadata;

/// Old name of [`ContainerFileMetadataList`]
#[deprecated(since = "4.0.0", note = "use ContainerFileMetadataList")]
pub type ContainerFileList = ContainerFileMetadataList;

/// List of containers
pub type ContainerList = Page<Container>;

/// Code execution request
#[deprecated(
    since = "4.0.0",
    note = "the API has no endpoint that runs code in a container; use the code_interpreter tool with ResponsesApiV2"
)]
#[derive(Debug, Clone, Ser, De)]
pub struct CodeExecutionRequest {
    /// Python code to execute
    pub code: String,

    /// Execution timeout in milliseconds
    #[serde(skip_serializing_if = "Option::is_none")]
    pub timeout_ms: Option<u32>,

    /// Whether to include output in response
    #[serde(skip_serializing_if = "Option::is_none")]
    pub include_output: Option<bool>,
}

/// Code execution result
#[deprecated(
    since = "4.0.0",
    note = "the API has no endpoint that runs code in a container; use the code_interpreter tool with ResponsesApiV2"
)]
#[allow(deprecated)] // Refers to other deprecated types.
#[derive(Debug, Clone, Ser, De)]
pub struct CodeExecutionResult {
    /// Execution ID
    pub id: String,

    /// Execution status
    #[deprecated(
        since = "4.0.0",
        note = "the API has no endpoint that runs code in a container; use the code_interpreter tool with ResponsesApiV2"
    )]
    pub status: ExecutionStatus,

    /// Standard output
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stdout: Option<String>,

    /// Standard error
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stderr: Option<String>,

    /// Exit code
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exit_code: Option<i32>,

    /// Execution time in milliseconds
    #[serde(skip_serializing_if = "Option::is_none")]
    pub execution_time_ms: Option<u32>,

    /// Files created during execution
    #[serde(default)]
    pub created_files: Vec<ContainerFileMetadata>,

    /// Files modified during execution
    #[serde(default)]
    pub modified_files: Vec<ContainerFileMetadata>,

    /// Execution error if any
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,

    /// Memory used during execution in MB
    #[serde(skip_serializing_if = "Option::is_none")]
    pub memory_used_mb: Option<u32>,

    /// Citations for code output
    #[serde(default)]
    pub citations: Vec<CodeCitation>,
}

/// Execution status
#[deprecated(
    since = "4.0.0",
    note = "the API has no endpoint that runs code in a container; use the code_interpreter tool with ResponsesApiV2"
)]
#[derive(Debug, Clone, Ser, De, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ExecutionStatus {
    /// Code is being executed
    Running,
    /// Execution completed successfully
    Success,
    /// Execution failed with error
    Failed,
    /// Execution timed out
    Timeout,
    /// Execution was cancelled
    Cancelled,
}

/// Code citation for tracking sources
#[deprecated(
    since = "4.0.0",
    note = "the API has no endpoint that runs code in a container; use the code_interpreter tool with ResponsesApiV2"
)]
#[derive(Debug, Clone, Ser, De)]
pub struct CodeCitation {
    /// Citation type (e.g., "file", "url", "library")
    pub citation_type: String,

    /// Source of the citation
    pub source: String,

    /// Line numbers referenced (if applicable)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lines: Option<Vec<u32>>,

    /// Additional metadata
    #[serde(default)]
    pub metadata: HashMap<String, serde_json::Value>,
}

/// Parameters for listing containers
#[derive(Debug, Clone, Default, Ser, De)]
pub struct ListContainersParams {
    /// Maximum number of containers to return
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,

    /// Container ID to list after
    #[serde(skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,

    /// Order by creation date ("asc" or "desc")
    #[serde(skip_serializing_if = "Option::is_none")]
    pub order: Option<String>,

    /// Only containers with this name
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

/// Enhanced Code Interpreter configuration with container support
#[deprecated(
    since = "4.0.0",
    note = "no request takes this type; configure the code_interpreter tool of ResponsesApiV2"
)]
#[derive(Debug, Clone, Ser, De)]
pub struct EnhancedCodeInterpreterConfig {
    /// Container mode: "auto" or "explicit"
    #[serde(skip_serializing_if = "Option::is_none")]
    pub container_mode: Option<ContainerMode>,

    /// Container ID for explicit mode
    #[serde(skip_serializing_if = "Option::is_none")]
    pub container_id: Option<String>,

    /// Container configuration for auto mode
    #[serde(skip_serializing_if = "Option::is_none")]
    pub container_config: Option<ContainerConfig>,

    /// Programming language (currently only Python)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,

    /// Maximum execution time in milliseconds
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_execution_time_ms: Option<u32>,

    /// Available libraries/packages
    #[serde(skip_serializing_if = "Option::is_none")]
    pub libraries: Option<Vec<String>>,

    /// File IDs accessible to the interpreter
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file_ids: Option<Vec<String>>,

    /// Whether to persist container after execution
    #[serde(skip_serializing_if = "Option::is_none")]
    pub persist_container: Option<bool>,

    /// Whether to include file citations in responses
    #[serde(skip_serializing_if = "Option::is_none")]
    pub include_citations: Option<bool>,
}

/// Container mode for Code Interpreter
#[derive(Debug, Clone, Ser, De, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
#[derive(Default)]
pub enum ContainerMode {
    /// Automatically create and manage containers
    #[default]
    Auto,
    /// Use explicitly created containers
    Explicit,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn inline_skills_are_sent_as_base64_zip() {
        let skill = ContainerSkill::inline_zip("csv", "Reads CSV files", b"PK");
        assert_eq!(
            serde_json::to_value(skill).unwrap(),
            json!({"type": "inline", "name": "csv", "description": "Reads CSV files",
                "source": {"type": "base64", "media_type": "application/zip", "data": "UEs="}})
        );
    }

    #[test]
    fn domain_secrets_stay_out_of_debug_output() {
        let secret = ContainerDomainSecret::new("example.com", "TOKEN", "hunter2");
        assert!(!format!("{secret:?}").contains("hunter2"));
    }
}
