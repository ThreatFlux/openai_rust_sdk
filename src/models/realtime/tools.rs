//! Tools of Realtime sessions

use crate::models::shapes::{Change, Secret, Unmodeled, string_enum};
use crate::models::wire::settings;
use crate::{De, Ser};
use serde_json::{Map, Value};
use std::collections::HashMap;

/// A tool the model may use
#[derive(Debug, Clone, PartialEq, Ser, De)]
#[serde(tag = "type")]
#[non_exhaustive]
pub enum RealtimeTool {
    /// A function that your application runs
    #[serde(rename = "function")]
    Function(RealtimeFunctionTool),
    /// Tools of a remote MCP server, which the API calls itself
    #[serde(rename = "mcp")]
    Mcp(Box<RealtimeMcpTool>),
    /// A tool this SDK doesn't model
    #[serde(untagged)]
    Other(Unmodeled<Value>),
}

impl From<RealtimeFunctionTool> for RealtimeTool {
    fn from(tool: RealtimeFunctionTool) -> Self {
        Self::Function(tool)
    }
}

impl From<RealtimeMcpTool> for RealtimeTool {
    fn from(tool: RealtimeMcpTool) -> Self {
        Self::Mcp(Box::new(tool))
    }
}

settings! {
    /// A function that your application runs
    RealtimeFunctionTool {
        /// Name of the function
        name: String => with_name,
        /// When and how to call it, and what to tell the user meanwhile
        description: String => with_description,
        /// JSON Schema of the arguments
        parameters: Value => with_parameters,
    }
}

impl RealtimeFunctionTool {
    /// Describe a function by its name, purpose and the JSON Schema of its arguments
    #[must_use]
    pub fn function(
        name: impl Into<String>,
        description: impl Into<String>,
        parameters: Value,
    ) -> Self {
        Self::new()
            .with_name(name)
            .with_description(description)
            .with_parameters(parameters)
    }
}

settings! {
    /// Selects tools of an MCP server
    RealtimeMcpToolFilter {
        /// Names of the tools
        tool_names: Vec<String> => with_tool_names,
        /// Select tools by whether they only read data
        read_only: bool => with_read_only,
    }
}

/// Which tools of an MCP server the model sees
#[derive(Debug, Clone, PartialEq, Ser, De)]
#[serde(untagged)]
#[non_exhaustive]
pub enum RealtimeMcpAllowedTools {
    /// Tools by name
    Names(Vec<String>),
    /// Tools by filter
    Filter(RealtimeMcpToolFilter),
}

settings! {
    /// Tools that always or never need approval
    RealtimeMcpApprovalFilter {
        /// Tools that need approval
        always: RealtimeMcpToolFilter => with_always,
        /// Tools that don't
        never: RealtimeMcpToolFilter => with_never,
    }
}

/// Which calls to an MCP server need your approval
#[derive(Debug, Clone, PartialEq, Ser, De)]
#[serde(rename_all = "lowercase")]
#[non_exhaustive]
pub enum RealtimeMcpApproval {
    /// Every call. This is the default.
    Always,
    /// No call
    Never,
    /// Depends on the tool
    #[serde(untagged)]
    Filter(Box<RealtimeMcpApprovalFilter>),
    /// A setting this SDK doesn't model
    #[serde(untagged)]
    Other(String),
}

settings! {
    /// Tools of a remote MCP server.
    ///
    /// Set one of `server_url`, `connector_id` and `tunnel_id`; the method that sets one clears
    /// the others. It also clears `authorization` and `headers`, which were meant for the previous
    /// server, so set them after it.
    RealtimeMcpTool {
        /// Label that identifies the server in tool calls. Required.
        server_label: String => with_server_label,
        /// URL of the server
        server_url: String => with_server_url [after leave_server],
        /// A service connector, such as `connector_gmail`
        connector_id: String => with_connector_id [after leave_server],
        /// A Secure MCP Tunnel
        tunnel_id: String => with_tunnel_id [after leave_server],
        /// OAuth access token for the server
        authorization: Secret => with_authorization,
        /// Context about the server for the model
        server_description: String => with_server_description,
        /// Whether the tools are found by tool search instead of listed up front
        defer_loading: bool => with_defer_loading,
        @nullable {
            /// HTTP headers sent to the server
            headers: HashMap<String, Secret> => with_headers, without_headers,
            /// Tools the model sees, all of them by default
            allowed_tools: RealtimeMcpAllowedTools => with_allowed_tools, without_allowed_tools,
            /// Who may call the tools, `direct` or `programmatic`
            allowed_callers: Vec<String> => with_allowed_callers, without_allowed_callers,
            /// Calls that need your approval
            require_approval: RealtimeMcpApproval => with_require_approval, without_require_approval,
        }
    }
}

impl RealtimeMcpTool {
    /// Use an MCP server by its URL
    #[must_use]
    pub fn server(label: impl Into<String>, url: impl Into<String>) -> Self {
        Self::new().with_server_label(label).with_server_url(url)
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
            self.headers = Change::Keep;
        }
    }
}

/// How the model chooses tools
#[derive(Debug, Clone, PartialEq, Eq, Ser, De)]
#[serde(rename_all = "lowercase")]
#[non_exhaustive]
pub enum RealtimeToolChoice {
    /// The model decides
    Auto,
    /// Use no tool
    None,
    /// Use at least one tool
    Required,
    /// Use this tool
    #[serde(untagged)]
    Tool(RealtimeToolChoiceTarget),
    /// A choice this SDK doesn't model
    #[serde(untagged)]
    Other(Unmodeled<Value>),
}

/// The tool that the model has to use
#[derive(Debug, Clone, PartialEq, Eq, Ser, De)]
#[serde(tag = "type", rename_all = "lowercase")]
#[non_exhaustive]
pub enum RealtimeToolChoiceTarget {
    /// A function
    Function {
        /// Name of the function
        name: String,
    },
    /// A tool of an MCP server
    Mcp {
        /// Label of the server
        server_label: String,
        /// Name of the tool, or any tool of the server
        #[serde(default, skip_serializing_if = "Option::is_none")]
        name: Option<String>,
    },
}

impl RealtimeToolChoice {
    /// Make the model call this function
    pub fn function(name: impl Into<String>) -> Self {
        Self::Tool(RealtimeToolChoiceTarget::Function { name: name.into() })
    }
}

string_enum! {
    /// Whether the model answers with speech or text. The API takes one of them, not both.
    pub enum RealtimeModality {
        /// Speech with a transcript
        Audio = "audio",
        /// Text only
        Text = "text",
    }

    /// How much a reasoning model thinks before it answers
    pub enum RealtimeReasoningEffort {
        /// Least thinking
        Minimal = "minimal",
        /// Little thinking
        Low = "low",
        /// Medium thinking
        Medium = "medium",
        /// Much thinking
        High = "high",
        /// Most thinking
        Xhigh = "xhigh",
    }
}
