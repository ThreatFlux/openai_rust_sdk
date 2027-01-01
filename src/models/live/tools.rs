//! Tools of the Responses model behind a session

use crate::models::containers::{ContainerMemoryLimit, ContainerNetworkPolicy, ContainerSkill};
use crate::models::shapes::{Secret, Unmodeled, keep_settings, setters, string_enum};
use crate::{De, Ser};
use serde_json::{Map, Value};
use std::collections::HashMap;

string_enum! {
    /// Whether tool calls wait for approval.
    pub enum LiveApprovalPolicy {
        /// `always`.
        Always = "always",
        /// `never`.
        Never = "never",
    }
}

/// Picks tools of an MCP server.
#[derive(Debug, Clone, Default, Ser, De)]
#[non_exhaustive]
pub struct LiveMcpToolFilter {
    /// A list of tool names to match against.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_names: Option<Vec<String>>,
    /// Whether to allow only read-only tools for matching entries.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub read_only: Option<bool>,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

impl LiveMcpToolFilter {
    /// Start empty; every field is optional.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

setters! {
    LiveMcpToolFilter {
        with_tool_names(tool_names: Vec<String>);
        with_read_only(read_only: bool);
    }
}

/// Which tools wait for approval, and which never do.
#[derive(Debug, Clone, Default, Ser, De)]
#[non_exhaustive]
pub struct LiveApprovalFilter {
    /// A filter that forces approval for matching tools.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub always: Option<LiveMcpToolFilter>,
    /// A filter that skips approval for matching tools.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub never: Option<LiveMcpToolFilter>,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

impl LiveApprovalFilter {
    /// Start empty; every field is optional.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

setters! {
    LiveApprovalFilter {
        with_always(always: LiveMcpToolFilter);
        with_never(never: LiveMcpToolFilter);
    }
}

/// Which MCP tools need approval before they run.
#[derive(Debug, Clone, Ser, De)]
#[serde(untagged)]
#[non_exhaustive]
pub enum LiveRequireApproval {
    /// One policy for every tool.
    All(LiveApprovalPolicy),
    /// A policy for each group of tools.
    Filter(Box<LiveApprovalFilter>),
}

/// Which tools of an MCP server the session may use.
#[derive(Debug, Clone, Ser, De)]
#[serde(untagged)]
#[non_exhaustive]
pub enum LiveAllowedTools {
    /// Tools by name.
    Names(Vec<String>),
    /// Tools that match a filter.
    Filter(LiveMcpToolFilter),
}

string_enum! {
    /// Who may call a tool.
    pub enum LiveToolCaller {
        /// `direct`.
        Direct = "direct",
        /// `programmatic`.
        Programmatic = "programmatic",
    }
}

/// A function tool available to the Responses backend when the Live model delegates a task.
#[derive(Debug, Clone, Ser, De)]
#[non_exhaustive]
pub struct LiveFunctionTool {
    /// The name the delegated Responses model uses when calling this function.
    pub name: String,
    /// What the function does and when the delegated Responses model should call it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// JSON Schema of the function arguments.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parameters: Option<Value>,
    /// Whether the delegated Responses model must follow the function’s parameter schema exactly.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strict: Option<bool>,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

impl LiveFunctionTool {
    /// Create it from the required fields.
    #[must_use]
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            description: None,
            parameters: None,
            strict: None,
            extra: Unmodeled::default(),
        }
    }
}

setters! {
    LiveFunctionTool {
        with_description(description: into String);
        with_parameters(parameters: Value);
        with_strict(strict: bool);
    }
}

/// An MCP server whose tools the Responses model can use.
///
/// Set one of `server_url`, `connector_id` and `tunnel_id`; the method that sets one clears the
/// others. It also clears `authorization` and `headers`, which were meant for the previous server,
/// so set them after it.
#[derive(Debug, Clone, Default, Ser, De)]
#[non_exhaustive]
pub struct LiveMcpTool {
    /// A label used to identify the MCP server.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub server_label: Option<String>,
    /// The URL of the MCP server to connect to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub server_url: Option<String>,
    /// An optional human-readable description of the MCP server.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub server_description: Option<String>,
    /// Token for the MCP server. OpenAI leaves it out of returned session data.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub authorization: Option<Secret>,
    /// HTTP headers for the MCP server. OpenAI leaves them out of returned session data.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub headers: Option<HashMap<String, Secret>>,
    /// Which tools of the server the session may use.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub allowed_tools: Option<LiveAllowedTools>,
    /// Which tools need approval before they run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub require_approval: Option<LiveRequireApproval>,
    /// The ID of a built-in MCP connector. This field is deprecated for models released after
    /// September 1, 2026. Use `server_url` to connect to a remote MCP server, or `tunnel_id` to
    /// connect to a local MCP server.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub connector_id: Option<String>,
    /// The Secure MCP Tunnel ID to use instead of a direct server URL.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tunnel_id: Option<String>,
    /// The tool invocation context(s).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub allowed_callers: Option<Vec<LiveToolCaller>>,
    /// Whether this MCP tool should be deferred and discovered via tool search.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub defer_loading: Option<bool>,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

impl LiveMcpTool {
    /// Start empty; every field is optional.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Forget where the server is, and the credentials that were meant for it
    fn leave_server(&mut self) {
        let had_server =
            self.server_url.is_some() || self.connector_id.is_some() || self.tunnel_id.is_some();
        if had_server {
            self.server_url = None;
            self.connector_id = None;
            self.tunnel_id = None;
            self.authorization = None;
            self.headers = None;
        }
    }
}

setters! {
    LiveMcpTool {
        with_server_label(server_label: into String);
        with_server_url(server_url: into String) [after leave_server];
        with_server_description(server_description: into String);
        with_authorization(authorization: into Secret);
        with_headers(headers: HashMap<String, Secret>);
        with_allowed_tools(allowed_tools: LiveAllowedTools);
        with_require_approval(require_approval: LiveRequireApproval);
        with_connector_id(connector_id: into String) [after leave_server];
        with_tunnel_id(tunnel_id: into String) [after leave_server];
        with_allowed_callers(allowed_callers: Vec<LiveToolCaller>);
        with_defer_loading(defer_loading: bool);
    }
}

/// A skill on the application's own machine.
#[derive(Debug, Clone, Ser, De)]
#[non_exhaustive]
pub struct LiveLocalSkill {
    /// The name of the skill.
    pub name: String,
    /// The description of the skill.
    pub description: String,
    /// The path to the directory containing the skill.
    pub path: String,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

impl LiveLocalSkill {
    /// Create it from the required fields.
    #[must_use]
    pub fn new(
        name: impl Into<String>,
        description: impl Into<String>,
        path: impl Into<String>,
    ) -> Self {
        Self {
            name: name.into(),
            description: description.into(),
            path: path.into(),
            extra: Unmodeled::default(),
        }
    }
}

/// Settings of a container that OpenAI creates for the session.
#[derive(Debug, Clone, Default, Ser, De)]
#[non_exhaustive]
pub struct LiveContainerAuto {
    /// An optional list of uploaded files to make available to your code.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file_ids: Option<Vec<String>>,
    /// The memory limit for the container.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub memory_limit: Option<ContainerMemoryLimit>,
    /// What the container can reach.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub network_policy: Option<ContainerNetworkPolicy>,
    /// An optional list of skills referenced by id or inline data. Across all inline skills in this
    /// list, decoded ZIP data must total at most 50 MiB and Base64 text must total at most
    /// 70,254,592 characters, including line breaks. Skill references do not count toward these
    /// limits.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skills: Option<Vec<ContainerSkill>>,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

impl LiveContainerAuto {
    /// Start empty; every field is optional.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

setters! {
    LiveContainerAuto {
        with_file_ids(file_ids: Vec<String>);
        with_memory_limit(memory_limit: ContainerMemoryLimit);
        with_network_policy(network_policy: ContainerNetworkPolicy);
        with_skills(skills: Vec<ContainerSkill>);
    }
}

/// Where shell commands run.
#[derive(Debug, Clone, Ser, De)]
#[serde(tag = "type", rename_all = "snake_case")]
#[non_exhaustive]
pub enum LiveShellEnvironment {
    /// A container that OpenAI creates.
    ContainerAuto(LiveContainerAuto),
    /// A container that already exists.
    ContainerReference {
        /// The ID of the container.
        container_id: String,
    },
    /// The application's own machine.
    Local {
        /// Skills available there.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        skills: Option<Vec<LiveLocalSkill>>,
    },
}

/// A tool for the Responses model behind a session.
///
/// OpenAI documents only the `type` of the tools without fields here. One that has further
/// fields is read as [`Other`](Self::Other), which also sends a tool object this enum cannot
/// express.
#[derive(Debug, Clone, Ser, De)]
#[serde(tag = "type", rename_all = "snake_case", remote = "Self")]
#[non_exhaustive]
pub enum LiveTool {
    /// A function that the application runs.
    Function(LiveFunctionTool),
    /// Web search.
    WebSearch,
    /// File search.
    FileSearch,
    /// Code Interpreter.
    CodeInterpreter,
    /// Shell commands.
    Shell {
        /// Where the commands run.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        environment: Option<LiveShellEnvironment>,
    },
    /// Image generation.
    ImageGeneration,
    /// Tools of an MCP server.
    Mcp(Box<LiveMcpTool>),
    /// A custom tool.
    Custom,
    /// A tool namespace.
    Namespace,
    /// Tool search.
    ToolSearch,
    /// Programmatic tool calling.
    ProgrammaticToolCalling,
    /// Computer use.
    Computer,
    /// Patches to files.
    ApplyPatch,
    /// A tool this SDK doesn't model, kept as raw JSON.
    #[serde(untagged)]
    Other(Unmodeled<Value>),
}

keep_settings! {
    LiveTool: WebSearch | FileSearch | CodeInterpreter | ImageGeneration | Custom | Namespace
        | ToolSearch | ProgrammaticToolCalling | Computer | ApplyPatch
}

string_enum! {
    /// How freely the model picks tools.
    pub enum LiveToolChoiceMode {
        /// `auto`.
        Auto = "auto",
        /// `none`.
        None = "none",
        /// `required`.
        Required = "required",
    }
}

/// Which tool the Responses model has to use.
#[derive(Debug, Clone, Ser, De)]
#[serde(untagged)]
#[non_exhaustive]
pub enum LiveToolChoice {
    /// Leave the pick to the model, forbid tools, or require one.
    Mode(LiveToolChoiceMode),
    /// Require one tool, or limit the pick to some tools.
    Tool(LiveToolSelector),
}

/// A tool, or a group of tools, to choose from.
#[derive(Debug, Clone, Ser, De)]
#[serde(tag = "type", rename_all = "snake_case")]
#[non_exhaustive]
pub enum LiveToolSelector {
    /// A function by name.
    Function {
        /// The name of the function.
        name: String,
    },
    /// A tool of an MCP server.
    Mcp {
        /// The label of the MCP server.
        server_label: String,
        /// The name of the tool. Leave it out to allow any tool of the server.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        name: Option<String>,
    },
    /// A custom tool by name.
    Custom {
        /// The name of the tool.
        name: String,
    },
    /// File search.
    FileSearch,
    /// Web search.
    WebSearch,
    /// The preview version of web search.
    WebSearchPreview,
    /// Image generation.
    ImageGeneration,
    /// Computer use.
    Computer,
    /// Code Interpreter.
    CodeInterpreter,
    /// Programmatic tool calling.
    ProgrammaticToolCalling,
    /// Shell commands.
    Shell,
    /// Patches to files.
    ApplyPatch,
    /// Limits the pick to the listed tools.
    AllowedTools {
        /// The tools to pick from.
        tools: Vec<LiveToolSelector>,
        /// Whether a tool call is required.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        mode: Option<LiveToolChoiceMode>,
    },
    /// A selector this SDK doesn't model, kept as raw JSON.
    #[serde(untagged)]
    Other(Unmodeled<Value>),
}
