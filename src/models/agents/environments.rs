//! Workspaces an agent runs in, their files, and reusable templates

use crate::models::shapes::{Secret, Unmodeled, setters, string_enum};
use crate::{De, Ser};
use serde_json::{Map, Value};
use std::collections::HashMap;

string_enum! {
    /// The kind of execution environment.
    pub enum EnvironmentType {
        /// `openai_hosted`.
        OpenAiHosted = "openai_hosted",
        /// `self_hosted`.
        SelfHosted = "self_hosted",
    }
}

string_enum! {
    /// The public lifecycle status of an execution environment.
    pub enum EnvironmentStatus {
        /// `pending`.
        Pending = "pending",
        /// `ready`.
        Ready = "ready",
        /// `connected`.
        Connected = "connected",
        /// `disconnected`.
        Disconnected = "disconnected",
        /// `suspended`.
        Suspended = "suspended",
        /// `expired`.
        Expired = "expired",
        /// `failed`.
        Failed = "failed",
    }
}

string_enum! {
    /// The CPU and memory tier for a new OpenAI-hosted session environment.
    pub enum ContainerSize {
        /// `small`.
        Small = "small",
        /// `medium`.
        Medium = "medium",
        /// `large`.
        Large = "large",
    }
}

string_enum! {
    /// The network access mode for an OpenAI-hosted environment.
    pub enum NetworkAccess {
        /// `enabled`.
        Enabled = "enabled",
        /// `disabled`.
        Disabled = "disabled",
        /// `restricted`.
        Restricted = "restricted",
    }
}

/// Packages to install in an OpenAI-hosted environment.
#[derive(Debug, Clone, Default, Ser, De)]
#[non_exhaustive]
pub struct EnvironmentPackages {
    /// Python packages to install. Defaults to an empty list.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub python: Option<Vec<String>>,
    /// System packages to install. Defaults to an empty list.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub system: Option<Vec<String>>,
    /// npm packages to install globally. Defaults to an empty list.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub npm: Option<Vec<String>>,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

impl EnvironmentPackages {
    /// Start empty; every field is optional.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

setters! {
    EnvironmentPackages {
        with_python(python: Vec<String>);
        with_system(system: Vec<String>);
        with_npm(npm: Vec<String>);
    }
}

/// A confidential setup command executed before the hosted agent starts.
#[derive(Debug, Clone, Ser, De)]
#[non_exhaustive]
pub struct SetupCommand {
    /// The shell command to execute.
    pub command: Secret,
    /// The absolute working directory. Defaults to `/workspace`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cwd: Option<String>,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

impl SetupCommand {
    /// Create it from the required fields.
    #[must_use]
    pub fn new(command: impl Into<Secret>) -> Self {
        Self {
            command: command.into(),
            cwd: None,
            extra: Unmodeled::default(),
        }
    }
}

setters! {
    SetupCommand {
        with_cwd(cwd: into String);
    }
}

/// Network access for an OpenAI-hosted environment.
#[derive(Debug, Clone, Ser, De)]
#[non_exhaustive]
pub struct NetworkPolicy {
    /// The environment's network access mode.
    pub access: NetworkAccess,
    /// Domains the environment may access when network access is restricted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub allowed_domains: Option<Vec<String>>,
    /// Domains blocked for both executor and browser when access is restricted. A nonempty list
    /// requires `access: restricted` and cannot be combined with nonempty `allowed_domains`.
    /// Wildcard domains are not supported.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blocked_domains: Option<Vec<String>>,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

impl NetworkPolicy {
    /// Create it from the required fields.
    #[must_use]
    pub fn new(access: NetworkAccess) -> Self {
        Self {
            access,
            allowed_domains: None,
            blocked_domains: None,
            extra: Unmodeled::default(),
        }
    }

    /// Forget both lists before one is set, because the API doesn't take them together
    fn forget_domains(&mut self) {
        self.allowed_domains = None;
        self.blocked_domains = None;
    }
}

setters! {
    NetworkPolicy {
        with_allowed_domains(allowed_domains: Vec<String>) [after forget_domains];
        with_blocked_domains(blocked_domains: Vec<String>) [after forget_domains];
    }
}

/// Desktop configuration for an OpenAI-hosted environment.
#[derive(Debug, Clone, Ser, De)]
#[non_exhaustive]
pub struct Desktop {
    /// Whether to provision the desktop and its browser proxy.
    pub enabled: bool,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

impl Desktop {
    /// Create it from the required fields.
    #[must_use]
    pub fn new(enabled: bool) -> Self {
        Self {
            enabled,
            extra: Unmodeled::default(),
        }
    }
}

/// A zip bundle sent inline as base64.
#[derive(Debug, Clone, Ser, De)]
#[non_exhaustive]
pub struct ZipSource {
    /// The type of the object. Always `base64`.
    #[serde(rename = "type")]
    pub type_field: String,
    /// The archive media type, always `application/zip`.
    pub media_type: String,
    /// Standard-base64 encoded ZIP archive bytes.
    pub data: String,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

impl ZipSource {
    /// Create it from the required fields.
    #[must_use]
    pub fn new(data: impl Into<String>) -> Self {
        Self {
            type_field: "base64".to_string(),
            media_type: "application/zip".to_string(),
            data: data.into(),
            extra: Unmodeled::default(),
        }
    }
}

/// Supplies a skill ZIP directly in the session request.
#[derive(Debug, Clone, Ser, De)]
#[non_exhaustive]
pub struct InlineSkill {
    /// The skill name declared in `SKILL.md`.
    pub name: String,
    /// The skill description declared in `SKILL.md`.
    pub description: String,
    /// The inline ZIP archive.
    pub source: ZipSource,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

impl InlineSkill {
    /// Create it from the required fields.
    #[must_use]
    pub fn new(name: impl Into<String>, description: impl Into<String>, source: ZipSource) -> Self {
        Self {
            name: name.into(),
            description: description.into(),
            source,
            extra: Unmodeled::default(),
        }
    }
}

/// Supplies a plugin ZIP directly in the session request.
#[derive(Debug, Clone, Ser, De)]
#[non_exhaustive]
pub struct InlinePlugin {
    /// The type of the object. Always `inline`.
    #[serde(rename = "type")]
    pub type_field: String,
    /// The plugin name declared in `.codex-plugin/plugin.json`.
    pub name: String,
    /// The plugin description declared in `.codex-plugin/plugin.json`.
    pub description: String,
    /// The inline ZIP archive.
    pub source: ZipSource,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

impl InlinePlugin {
    /// Create it from the required fields.
    #[must_use]
    pub fn new(name: impl Into<String>, description: impl Into<String>, source: ZipSource) -> Self {
        Self {
            type_field: "inline".to_string(),
            name: name.into(),
            description: description.into(),
            source,
            extra: Unmodeled::default(),
        }
    }
}

/// A skill to add to an environment.
#[derive(Debug, Clone, Ser, De)]
#[serde(tag = "type")]
#[non_exhaustive]
pub enum SkillInput {
    /// References a skill by ID.
    #[serde(rename = "skill_reference")]
    SkillReference {
        /// A project skill ID from `/v1/skills`. Beta agent environments also accept OpenAI
        /// skills by ID, such as `openai/diagnose-ci-jobs`.
        skill_id: String,
        /// The skill version, a positive integer or `latest`; omission selects the default.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        version: Option<String>,
    },
    /// Supplies a skill ZIP directly in the session request.
    #[serde(rename = "inline")]
    Inline(InlineSkill),
    /// A variant this SDK doesn't model, as received.
    #[serde(untagged)]
    Other(Unmodeled<Value>),
}

/// A skill of an environment.
#[derive(Debug, Clone, Ser, De)]
#[serde(tag = "type")]
#[non_exhaustive]
pub enum EnvironmentSkill {
    /// A skill installed by reference.
    #[serde(rename = "skill_reference")]
    SkillReference {
        /// The referenced skill ID.
        skill_id: String,
        /// The concrete skill version installed for this session.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        version: Option<String>,
        /// The installed skill name.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        name: Option<String>,
        /// The installed skill description.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        description: Option<String>,
    },
    /// A skill installed from an inline ZIP archive.
    #[serde(rename = "inline")]
    Inline {
        /// The installed skill name.
        name: String,
        /// The installed skill description.
        description: String,
    },
    /// A variant this SDK doesn't model, as received.
    #[serde(untagged)]
    Other(Unmodeled<Value>),
}

/// A plugin installed from an inline ZIP archive.
#[derive(Debug, Clone, Ser, De)]
pub struct EnvironmentPlugin {
    /// The type of the object. Always `inline`.
    #[serde(rename = "type")]
    pub type_field: String,
    /// The installed plugin name.
    pub name: String,
    /// The installed plugin description.
    pub description: String,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

/// A file to put into an environment.
#[derive(Debug, Clone, Ser, De)]
#[serde(tag = "type")]
#[non_exhaustive]
pub enum FileInput {
    /// A file previously uploaded through the OpenAI Files API.
    #[serde(rename = "file_id")]
    FileId {
        /// The ID of the uploaded file.
        file_id: String,
        /// The absolute destination path inside `/workspace`.
        path: String,
    },
    /// A file supplied directly as standard-base64 data.
    #[serde(rename = "inline")]
    Inline {
        /// The standard-base64-encoded file contents.
        data: Secret,
        /// The absolute destination path inside `/workspace`.
        path: String,
    },
    /// A variant this SDK doesn't model, as received.
    #[serde(untagged)]
    Other(Unmodeled<Value>),
}

/// A file that was put into an environment at its creation.
#[derive(Debug, Clone, Ser, De)]
#[serde(tag = "type")]
#[non_exhaustive]
pub enum MountedFile {
    /// A file copied from the OpenAI Files API.
    #[serde(rename = "file_id")]
    FileId {
        /// The session-scoped ID of the file in the execution environment.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        id: Option<String>,
        /// The ID of the uploaded file.
        file_id: String,
        /// The file's absolute path inside the environment.
        path: String,
        /// The decoded file size in bytes.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        size_bytes: Option<u64>,
    },
    /// A file supplied inline when the session was created.
    #[serde(rename = "inline")]
    Inline {
        /// The session-scoped ID of the file in the execution environment.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        id: Option<String>,
        /// The file's absolute path inside the environment.
        path: String,
        /// The decoded file size in bytes.
        size_bytes: u64,
    },
    /// A variant this SDK doesn't model, as received.
    #[serde(untagged)]
    Other(Unmodeled<Value>),
}

/// The execution environment and optional reusable template for a session.
#[derive(Debug, Clone, Ser, De)]
#[serde(tag = "type")]
#[non_exhaustive]
pub enum EnvironmentConfig {
    /// Runs the agent without an execution environment.
    #[serde(rename = "none")]
    None,
    /// An existing OpenAI-hosted environment or new inline/template-based hosted configuration.
    #[serde(rename = "openai_hosted")]
    OpenAiHosted(Box<HostedEnvironmentConfig>),
    /// An application-hosted environment configured inline.
    #[serde(rename = "self_hosted")]
    SelfHosted(SelfHostedEnvironmentConfig),
    /// A variant this SDK doesn't model, as received.
    #[serde(untagged)]
    Other(Unmodeled<Value>),
}

/// Settings of an OpenAI-hosted workspace.
#[derive(Debug, Clone, Default, Ser, De)]
#[non_exhaustive]
pub struct HostedEnvironmentConfig {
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
    /// An existing prewarmed environment. Cannot be combined with a template or inline
    /// configuration.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub environment_id: Option<String>,
    /// A reusable hosted template applied before inline session configuration. Omitted fields
    /// inherit the template; network overrides cannot broaden its policy.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub environment_template_id: Option<String>,
    /// The hosted container size. Omission selects the medium tier.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub container_size: Option<ContainerSize>,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

impl HostedEnvironmentConfig {
    /// Start empty; every field is optional.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Use an existing environment. It replaces every other setting, and any other setting
    /// replaces it, because the API doesn't take them together.
    #[must_use]
    pub fn with_environment_id(self, environment_id: impl Into<String>) -> Self {
        Self {
            environment_id: Some(environment_id.into()),
            extra: self.extra,
            ..Self::default()
        }
    }

    /// Forget the existing environment, before a setting for a new one
    fn leave_environment(&mut self) {
        self.environment_id = None;
    }
}

setters! {
    HostedEnvironmentConfig {
        with_packages(packages: EnvironmentPackages) [after leave_environment];
        with_setup_commands(setup_commands: Vec<SetupCommand>) [after leave_environment];
        with_network(network: NetworkPolicy) [after leave_environment];
        with_desktop(desktop: Desktop) [after leave_environment];
        with_env(env: HashMap<String, Secret>) [after leave_environment];
        with_capability_directories(capability_directories: Vec<String>) [after leave_environment];
        with_skills(skills: Vec<SkillInput>) [after leave_environment];
        with_plugins(plugins: Vec<InlinePlugin>) [after leave_environment];
        with_files(files: Vec<FileInput>) [after leave_environment];
        with_environment_template_id(environment_template_id: into String) [after leave_environment];
        with_container_size(container_size: ContainerSize) [after leave_environment];
    }
}

/// Settings of a workspace that the caller runs.
#[derive(Debug, Clone, Ser, De)]
#[non_exhaustive]
pub struct SelfHostedEnvironmentConfig {
    /// Directories that contain capabilities exposed to the agent. Defaults to an empty list.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub capability_directories: Option<Vec<String>>,
    /// Absolute project directory inside the self-hosted environment.
    pub workspace_directory: String,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

impl SelfHostedEnvironmentConfig {
    /// Create it from the required fields.
    #[must_use]
    pub fn new(workspace_directory: impl Into<String>) -> Self {
        Self {
            capability_directories: None,
            workspace_directory: workspace_directory.into(),
            extra: Unmodeled::default(),
        }
    }
}

setters! {
    SelfHostedEnvironmentConfig {
        with_capability_directories(capability_directories: Vec<String>);
    }
}

/// The execution environment for a session.
#[derive(Debug, Clone, Ser, De)]
#[serde(tag = "type")]
#[non_exhaustive]
pub enum Environment {
    /// The session talks to CCA without selecting or provisioning an execution environment.
    #[serde(rename = "none")]
    None,
    /// An environment hosted by OpenAI.
    #[serde(rename = "openai_hosted")]
    OpenAiHosted(Box<HostedEnvironment>),
    /// An environment hosted by the application.
    #[serde(rename = "self_hosted")]
    SelfHosted(SelfHostedEnvironment),
    /// A variant this SDK doesn't model, as received.
    #[serde(untagged)]
    Other(Unmodeled<Value>),
}

/// An OpenAI-hosted workspace as resolved by the API.
#[derive(Debug, Clone, Ser, De)]
pub struct HostedEnvironment {
    /// The public ID of the environment.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// The effective CPU and memory tier, or null when unknown or outside the public tiers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub container_size: Option<ContainerSize>,
    /// Packages installed in the environment.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub packages: Option<EnvironmentPackages>,
    /// The effective network access policy for the environment.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub network: Option<NetworkPolicy>,
    /// The effective desktop configuration.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub desktop: Option<Desktop>,
    /// Directories that contain capabilities exposed to the agent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub capability_directories: Option<Vec<String>>,
    /// Skills installed in the environment, excluding their archive contents.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skills: Option<Vec<EnvironmentSkill>>,
    /// Plugins installed in the environment, excluding their archive contents.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plugins: Option<Vec<EnvironmentPlugin>>,
    /// Files available in the environment, excluding their contents.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub files: Option<Vec<MountedFile>>,
    /// All setup commands for an agent published by OpenAI, or null for a project agent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub setup_commands: Option<Vec<SetupCommand>>,
    /// An existing environment reference, or null when provisioning a new environment.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub environment_id: Option<String>,
    /// A template reference, or null when no template is selected.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub environment_template_id: Option<String>,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

/// A workspace that the caller runs.
#[derive(Debug, Clone, Ser, De)]
pub struct SelfHostedEnvironment {
    /// Pass this URL unchanged to `codex exec-server --remote` when connecting this
    /// environment.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remote_url: Option<String>,
    /// The public ID of the environment.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// The absolute project directory inside the environment. Defaults to `/workspace`.
    pub workspace_directory: String,
    /// Directories that contain capabilities exposed to the agent.
    #[serde(default)]
    pub capability_directories: Vec<String>,
    /// An existing registration, or null to create a session-owned environment.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub environment_id: Option<String>,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}
