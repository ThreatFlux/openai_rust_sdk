//! Tools an agent can use

use crate::models::shapes::{Secret, Unmodeled, keep_settings, setters, string_enum};
use crate::{De, Ser};
use serde_json::{Map, Value};
use std::collections::HashMap;

string_enum! {
    /// The source used for web search results.
    pub enum WebSearchMode {
        /// `disabled`.
        Disabled = "disabled",
        /// `cached`.
        Cached = "cached",
        /// `live`.
        Live = "live",
    }
}

string_enum! {
    /// The amount of web search context made available to the model.
    pub enum WebSearchContextSize {
        /// `low`.
        Low = "low",
        /// `medium`.
        Medium = "medium",
        /// `high`.
        High = "high",
    }
}

string_enum! {
    /// Where outbound MCP HTTP connections originate.
    pub enum McpConnectionOrigin {
        /// `service`.
        Service = "service",
        /// `environment`.
        Environment = "environment",
    }
}

/// Approximate user location used to localize web search results.
#[derive(Debug, Clone, Default, Ser, De)]
#[non_exhaustive]
pub struct WebSearchLocation {
    /// The two-letter ISO country code, such as `US`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub country: Option<String>,
    /// The region or state name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub region: Option<String>,
    /// The city name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub city: Option<String>,
    /// The IANA timezone, such as `America/Los_Angeles`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timezone: Option<String>,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

impl WebSearchLocation {
    /// Start empty; every field is optional.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

setters! {
    WebSearchLocation {
        with_country(country: into String);
        with_region(region: into String);
        with_city(city: into String);
        with_timezone(timezone: into String);
    }
}

/// How to reach an MCP server.
#[derive(Debug, Clone, Ser, De)]
#[serde(tag = "type")]
#[non_exhaustive]
pub enum McpTransport {
    /// Connects to an MCP server over HTTP.
    #[serde(rename = "http")]
    Http(McpHttpTransport),
    /// Starts an MCP server as a local process.
    #[serde(rename = "stdio")]
    Stdio(McpStdioTransport),
    /// A variant this SDK doesn't model, as received.
    #[serde(untagged)]
    Other(Unmodeled<Value>),
}

/// An MCP server reached over HTTP.
#[derive(Debug, Clone, Ser, De)]
#[non_exhaustive]
pub struct McpHttpTransport {
    /// The URL of the MCP server.
    pub server_url: String,
    /// Bearer token for the server. Only sessions accept it; agents take a vault credential.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub authorization: Option<Secret>,
    /// Additional HTTP headers sent to the MCP server.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub headers: Option<HashMap<String, Secret>>,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

impl McpHttpTransport {
    /// Create it from the required fields.
    #[must_use]
    pub fn new(server_url: impl Into<String>) -> Self {
        Self {
            server_url: server_url.into(),
            authorization: None,
            headers: None,
            extra: Unmodeled::default(),
        }
    }
}

setters! {
    McpHttpTransport {
        with_authorization(authorization: into Secret);
        with_headers(headers: HashMap<String, Secret>);
    }
}

/// An MCP server started as a process in the environment.
#[derive(Debug, Clone, Ser, De)]
#[non_exhaustive]
pub struct McpStdioTransport {
    /// The command used to start the MCP server.
    pub command: String,
    /// Arguments passed to the MCP server command.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub args: Option<Vec<String>>,
    /// The working directory used to start the MCP server.
    pub cwd: String,
    /// Environment variables with their values. Only sessions accept them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub env: Option<HashMap<String, Secret>>,
    /// Environment variable names to inherit from the selected execution environment.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub env_vars: Option<Vec<String>>,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

impl McpStdioTransport {
    /// Create it from the required fields.
    #[must_use]
    pub fn new(command: impl Into<String>, cwd: impl Into<String>) -> Self {
        Self {
            command: command.into(),
            args: None,
            cwd: cwd.into(),
            env: None,
            env_vars: None,
            extra: Unmodeled::default(),
        }
    }
}

setters! {
    McpStdioTransport {
        with_args(args: Vec<String>);
        with_env(env: HashMap<String, Secret>);
        with_env_vars(env_vars: Vec<String>);
    }
}

/// A tool of an agent or session. Settings that only a session accepts say so.
#[derive(Debug, Clone, Ser, De)]
#[serde(tag = "type", remote = "Self")]
#[non_exhaustive]
pub enum AgentTool {
    /// A function defined by the application.
    #[serde(rename = "function")]
    Function(FunctionTool),
    /// Discovers deferred function tools and loads them into the model context.
    #[serde(rename = "tool_search")]
    ToolSearch,
    /// Enables calling tools from model-generated code.
    #[serde(rename = "programmatic_tool_calling")]
    ProgrammaticToolCalling {
        /// Whether tools can be called from model-generated code. Defaults to `true`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        enabled: Option<bool>,
    },
    /// Tools provided by a remote MCP server without stored credentials.
    #[serde(rename = "mcp")]
    Mcp(McpTool),
    /// Web search.
    #[serde(rename = "web_search")]
    WebSearch(WebSearchTool),
    /// Browser use in an OpenAI-hosted session.
    #[serde(rename = "computer_use")]
    ComputerUse {
        /// Whether computer tool outputs include screenshots. Defaults to `false`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        include_screenshots: Option<bool>,
    },
    /// Lets the agent manage its own scheduled wakeups.
    #[serde(rename = "automations")]
    Automations,
    /// Enables notes in a project-owned memory store.
    #[serde(rename = "memory")]
    Memory {
        /// Share an existing store in this project, or omit to create a store for the session.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        store_id: Option<String>,
        /// Additional instructions for this memory store.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        instructions: Option<String>,
        /// Deprecated response alias for `store_id`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        memory_store_id: Option<String>,
    },
    /// Search, list, and read indexed session history.
    #[serde(rename = "history")]
    History {
        /// Reuse a project-owned history store, or omit to create one.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        store_id: Option<String>,
    },
    /// A variant this SDK doesn't model, as received.
    #[serde(untagged)]
    Other(Unmodeled<Value>),
}

keep_settings! { AgentTool: ToolSearch | Automations }

/// A function that the caller runs.
#[derive(Debug, Clone, Ser, De)]
#[non_exhaustive]
pub struct FunctionTool {
    /// The name of the function.
    pub name: String,
    /// A description of what the function does.
    pub description: String,
    /// A JSON Schema object describing the function's arguments.
    #[serde(default)]
    pub parameters: Map<String, Value>,
    /// Whether this function is deferred and discovered through tool search. Defaults to
    /// `false`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub defer_loading: Option<bool>,
    /// Whether the agent continues without waiting for the function result. Defaults to
    /// `false`.
    #[serde(rename = "async", default, skip_serializing_if = "Option::is_none")]
    pub is_async: Option<bool>,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

impl FunctionTool {
    /// Create it from the required fields.
    #[must_use]
    pub fn new(
        name: impl Into<String>,
        description: impl Into<String>,
        parameters: Map<String, Value>,
    ) -> Self {
        Self {
            name: name.into(),
            description: description.into(),
            parameters,
            defer_loading: None,
            is_async: None,
            extra: Unmodeled::default(),
        }
    }
}

setters! {
    FunctionTool {
        with_defer_loading(defer_loading: bool);
        with_async(is_async: bool);
    }
}

/// Tools of an MCP server.
#[derive(Debug, Clone, Ser, De)]
#[non_exhaustive]
pub struct McpTool {
    /// A label used to identify the MCP server in tool calls.
    pub server_label: String,
    /// The vault credential selected for this MCP server. Optional when exactly one attached
    /// credential matches the server URL.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub credential_id: Option<String>,
    /// The credential-free transport used to connect to the MCP server.
    pub transport: McpTransport,
    /// Metadata included with requests to this MCP server.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub request_metadata: Option<Map<String, Value>>,
    /// The MCP tools the agent may call. All server tools are allowed when omitted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub allowed_tools: Option<Vec<String>>,
    /// Whether this MCP server must initialize before the first turn. Defaults to `false`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub required: Option<bool>,
    /// Selects where outbound MCP HTTP connections originate.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub connection_origin: Option<McpConnectionOrigin>,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

impl McpTool {
    /// Create it from the required fields.
    #[must_use]
    pub fn new(server_label: impl Into<String>, transport: McpTransport) -> Self {
        Self {
            server_label: server_label.into(),
            credential_id: None,
            transport,
            request_metadata: None,
            allowed_tools: None,
            required: None,
            connection_origin: None,
            extra: Unmodeled::default(),
        }
    }
}

setters! {
    McpTool {
        with_credential_id(credential_id: into String);
        with_request_metadata(request_metadata: Map<String, Value>);
        with_allowed_tools(allowed_tools: Vec<String>);
        with_required(required: bool);
        with_connection_origin(connection_origin: McpConnectionOrigin);
    }
}

/// Web search.
#[derive(Debug, Clone, Default, Ser, De)]
#[non_exhaustive]
pub struct WebSearchTool {
    /// The source used for web search results. Defaults to `live`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<WebSearchMode>,
    /// The amount of search context made available to the model. Defaults to `medium`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context_size: Option<WebSearchContextSize>,
    /// Domains the search may include.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub allowed_domains: Option<Vec<String>>,
    /// Approximate location used to localize search results.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<WebSearchLocation>,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

impl WebSearchTool {
    /// Start empty; every field is optional.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

setters! {
    WebSearchTool {
        with_mode(mode: WebSearchMode);
        with_context_size(context_size: WebSearchContextSize);
        with_allowed_domains(allowed_domains: Vec<String>);
        with_location(location: WebSearchLocation);
    }
}
