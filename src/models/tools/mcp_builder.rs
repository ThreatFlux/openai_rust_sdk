//! Builder for the tools of an MCP server

use super::{AllowedToolCaller, McpAllowedTools, McpApproval, McpConnector, McpTool};
use crate::models::shapes::Secret;
use crate::models::wire::tool_builder;

tool_builder! {
    /// Builder for the tools of an MCP server
    McpBuilder: McpTool => Mcp {
        text {
            server_description: String,
            authorization: Secret,
            allowed_tools: McpAllowedTools,
        }
        value {
            require_approval: McpApproval,
            allowed_callers: Vec<AllowedToolCaller>,
            defer_loading: bool,
        }
    }
}

impl McpBuilder {
    /// Use a server by its URL
    #[must_use]
    pub fn new(server_label: impl Into<String>, server_url: impl Into<String>) -> Self {
        McpTool::server(server_label, server_url).into()
    }

    /// Use a service connector. It needs an [`authorization`](Self::authorization) token.
    #[must_use]
    pub fn connector(server_label: impl Into<String>, connector: McpConnector) -> Self {
        McpTool::connector(server_label, connector).into()
    }

    /// Use a server behind a Secure MCP Tunnel
    #[must_use]
    pub fn tunnel(server_label: impl Into<String>, tunnel_id: impl Into<String>) -> Self {
        McpTool::tunnel(server_label, tunnel_id).into()
    }

    /// Add an HTTP header to requests to the server
    #[must_use]
    pub fn header(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.config
            .headers
            .get_or_insert_default()
            .insert(key.into(), Secret::from(value));
        self
    }
}

impl From<McpTool> for McpBuilder {
    fn from(config: McpTool) -> Self {
        Self { config }
    }
}
