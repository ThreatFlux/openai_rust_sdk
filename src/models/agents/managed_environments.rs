//! Environments created outside a session, their files, and reusable templates

use super::environments::{
    Desktop, EnvironmentConfig, EnvironmentPackages, EnvironmentPlugin, EnvironmentSkill,
    EnvironmentStatus, EnvironmentType, FileInput, InlinePlugin, MountedFile, NetworkPolicy,
    SetupCommand, SkillInput,
};
use crate::models::shapes::{Change, Secret, Unmodeled, setters};
use crate::{De, Ser};
use serde_json::{Map, Value};
use std::collections::HashMap;

/// Safe metadata for a first-class execution environment.
#[derive(Debug, Clone, Ser, De)]
pub struct AgentEnvironment {
    /// Whether the environment is hosted by OpenAI or by the application.
    #[serde(rename = "type")]
    pub type_field: EnvironmentType,
    /// The ID of the environment.
    pub id: String,
    /// The object type. Always `agent.environment`.
    pub object: String,
    /// The current environment connection status.
    pub status: EnvironmentStatus,
    /// Files installed in the environment, without their contents.
    #[serde(default)]
    pub files: Vec<MountedFile>,
    /// Skills installed in the environment, without their archive contents.
    #[serde(default)]
    pub skills: Vec<EnvironmentSkill>,
    /// Plugins installed in the environment, without their archive contents.
    #[serde(default)]
    pub plugins: Vec<EnvironmentPlugin>,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

/// Parameters for creating an execution environment before its sessions.
#[derive(Debug, Clone, Ser, De)]
#[non_exhaustive]
pub struct CreateAgentEnvironmentRequest {
    /// The required hosting type and its configuration.
    pub environment: EnvironmentConfig,
    /// The IDs of up to 10 vaults made available to an OpenAI-hosted environment.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vault_ids: Option<Vec<String>>,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

impl CreateAgentEnvironmentRequest {
    /// Create it from the required fields.
    #[must_use]
    pub fn new(environment: EnvironmentConfig) -> Self {
        Self {
            environment,
            vault_ids: None,
            extra: Unmodeled::default(),
        }
    }
}

setters! {
    CreateAgentEnvironmentRequest {
        with_vault_ids(vault_ids: Vec<String>);
    }
}

/// A file accepted for or present in an execution environment.
#[derive(Debug, Clone, Ser, De)]
pub struct EnvironmentFile {
    /// The object type. Always `agent.environment.file`.
    pub object: String,
    /// The ID of the environment containing this file.
    pub environment_id: String,
    /// The absolute file path inside the environment's workspace.
    pub path: String,
    /// The file size in bytes.
    pub size_bytes: u64,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

/// Reusable configuration that provisions a fresh OpenAI-hosted environment for each session.
#[derive(Debug, Clone, Ser, De)]
pub struct EnvironmentTemplate {
    /// The ID of the reusable environment template.
    pub id: String,
    /// An optional human-readable display name for the template.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The object type. Always `agent.environment.template`.
    pub object: String,
    /// The Unix timestamp, in seconds, when the template was created.
    pub created_at: u64,
    /// The Unix timestamp, in seconds, when the template was last updated.
    pub updated_at: u64,
    /// Packages installed in each fresh OpenAI-hosted environment.
    pub packages: EnvironmentPackages,
    /// Runtime network access for each OpenAI-hosted environment.
    pub network: NetworkPolicy,
    /// Desktop configuration for each OpenAI-hosted environment.
    pub desktop: Desktop,
    /// Directories that expose capabilities to the agent.
    #[serde(default)]
    pub capability_directories: Vec<String>,
    /// Safe skill metadata, preserving unresolved version selectors.
    #[serde(default)]
    pub skills: Vec<EnvironmentSkill>,
    /// Safe plugin metadata, excluding inline archive contents.
    #[serde(default)]
    pub plugins: Vec<EnvironmentPlugin>,
    /// Safe file metadata, excluding contents and session-scoped file IDs.
    #[serde(default)]
    pub files: Vec<MountedFile>,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

/// Parameters for creating a reusable, project-scoped OpenAI-hosted environment template.
#[derive(Debug, Clone, Default, Ser, De)]
#[non_exhaustive]
pub struct CreateEnvironmentTemplateRequest {
    /// Packages to install in the environment. Defaults to empty package lists.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub packages: Option<EnvironmentPackages>,
    /// Ordered, confidential setup commands. Command bodies are never returned.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub setup_commands: Option<Vec<SetupCommand>>,
    /// Network access policy for the environment. If omitted, the API version determines
    /// whether network access is enabled or disabled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub network: Option<NetworkPolicy>,
    /// Desktop provisioning. Omission or null inherits the template setting, or defaults to
    /// disabled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub desktop: Option<Desktop>,
    /// Environment variables made available to the agent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub env: Option<HashMap<String, Secret>>,
    /// Directories that contain capabilities exposed to the agent. Defaults to an empty list.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub capability_directories: Option<Vec<String>>,
    /// Skills referenced by ID or provided as inline ZIP archives. Defaults to an empty list.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skills: Option<Vec<SkillInput>>,
    /// Plugins provided as inline ZIP archives. Defaults to an empty list.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plugins: Option<Vec<InlinePlugin>>,
    /// Files available before the agent starts. Defaults to an empty list.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub files: Option<Vec<FileInput>>,
    /// An optional human-readable display name for the template.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

impl CreateEnvironmentTemplateRequest {
    /// Start empty; every field is optional.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

setters! {
    CreateEnvironmentTemplateRequest {
        with_packages(packages: EnvironmentPackages);
        with_setup_commands(setup_commands: Vec<SetupCommand>);
        with_network(network: NetworkPolicy);
        with_desktop(desktop: Desktop);
        with_env(env: HashMap<String, Secret>);
        with_capability_directories(capability_directories: Vec<String>);
        with_skills(skills: Vec<SkillInput>);
        with_plugins(plugins: Vec<InlinePlugin>);
        with_files(files: Vec<FileInput>);
        with_name(name: into String);
    }
}

/// Fields to replace on an existing reusable OpenAI-hosted environment template.
#[derive(Debug, Clone, Default, Ser)]
#[non_exhaustive]
pub struct UpdateEnvironmentTemplateRequest {
    /// A replacement human-readable display name, or `null` to clear the name.
    #[serde(skip_serializing_if = "Change::is_keep")]
    pub name: Change<String>,
    /// Packages installed before the runtime network policy applies.
    #[serde(skip_serializing_if = "Change::is_keep")]
    pub packages: Change<EnvironmentPackages>,
    /// Replacement confidential setup commands, never included in returned resources.
    #[serde(skip_serializing_if = "Change::is_keep")]
    pub setup_commands: Change<Vec<SetupCommand>>,
    /// Network access available after setup completes. Omit to preserve the current policy, or
    /// pass `null` to reset to the default policy.
    #[serde(skip_serializing_if = "Change::is_keep")]
    pub network: Change<NetworkPolicy>,
    /// Replacement desktop configuration, or null to disable the desktop.
    #[serde(skip_serializing_if = "Change::is_keep")]
    pub desktop: Change<Desktop>,
    /// Replacement confidential environment values.
    #[serde(skip_serializing_if = "Change::is_keep")]
    pub env: Change<HashMap<String, Secret>>,
    /// Directories that expose capabilities to the agent.
    #[serde(skip_serializing_if = "Change::is_keep")]
    pub capability_directories: Change<Vec<String>>,
    /// Replacement skill configuration installed for each new session.
    #[serde(skip_serializing_if = "Change::is_keep")]
    pub skills: Change<Vec<SkillInput>>,
    /// Replacement plugin configuration installed for each new session.
    #[serde(skip_serializing_if = "Change::is_keep")]
    pub plugins: Change<Vec<InlinePlugin>>,
    /// Replacement file configuration materialized for each new session.
    #[serde(skip_serializing_if = "Change::is_keep")]
    pub files: Change<Vec<FileInput>>,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

impl UpdateEnvironmentTemplateRequest {
    /// Start empty; every field is optional.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

setters! {
    UpdateEnvironmentTemplateRequest {
        nullable with_name clear_name(name: into String);
        nullable with_packages clear_packages(packages: EnvironmentPackages);
        nullable with_setup_commands clear_setup_commands(setup_commands: Vec<SetupCommand>);
        nullable with_network clear_network(network: NetworkPolicy);
        nullable with_desktop clear_desktop(desktop: Desktop);
        nullable with_env clear_env(env: HashMap<String, Secret>);
        nullable with_capability_directories clear_capability_directories(capability_directories: Vec<String>);
        nullable with_skills clear_skills(skills: Vec<SkillInput>);
        nullable with_plugins clear_plugins(plugins: Vec<InlinePlugin>);
        nullable with_files clear_files(files: Vec<FileInput>);
    }
}
