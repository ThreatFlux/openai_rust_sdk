//! MCP (Model Context Protocol) tool settings

use super::AllowedToolCaller;
use crate::models::shapes::{Secret, string_enum};
use crate::models::wire::tool_config;
use crate::{De, Ser};
use std::collections::HashMap;

string_enum! {
    /// A service that OpenAI connects to on the user's behalf
    pub enum McpConnector {
        /// Dropbox
        Dropbox = "connector_dropbox",
        /// Gmail
        Gmail = "connector_gmail",
        /// Google Calendar
        GoogleCalendar = "connector_googlecalendar",
        /// Google Drive
        GoogleDrive = "connector_googledrive",
        /// Microsoft Teams
        MicrosoftTeams = "connector_microsoftteams",
        /// Outlook Calendar
        OutlookCalendar = "connector_outlookcalendar",
        /// Outlook Email
        OutlookEmail = "connector_outlookemail",
        /// SharePoint
        SharePoint = "connector_sharepoint",
    }
}

tool_config! {
    /// The tools of an MCP server.
    ///
    /// Set exactly one of `server_url`, `connector_id` and `tunnel_id`; [`McpTool::server`],
    /// [`McpTool::connector`] and [`McpTool::tunnel`] do, and the method that sets one of them
    /// clears the others. It also clears `authorization` and `headers`, which were meant for the
    /// previous server, so set them after it.
    McpTool {
        required {
            /// Label that names the server in tool calls
            server_label: String,
        }
        text {
            /// URL of the server
            server_url: String => with_server_url [after leave_server],
            /// ID of a Secure MCP Tunnel
            tunnel_id: String => with_tunnel_id [after leave_server],
            /// What the server offers
            server_description: String => with_server_description,
            /// OAuth access token for the server or connector
            authorization: Secret => with_authorization,
            /// Tools the model may use. All of them if absent.
            allowed_tools: McpAllowedTools => with_allowed_tools,
        }
        value {
            /// Service to connect to
            connector_id: McpConnector => with_connector_id [after leave_server],
            /// HTTP headers to send to the server
            headers: HashMap<String, Secret> => with_headers,
            /// Which calls need approval. The API defaults to all.
            require_approval: McpApproval => with_require_approval,
            /// Who may call the tools
            allowed_callers: Vec<AllowedToolCaller> => with_allowed_callers,
            /// Whether the tools are loaded through tool search
            defer_loading: bool => with_defer_loading,
        }
    }
}

impl McpTool {
    /// Use a server by its URL
    #[must_use]
    pub fn server(label: impl Into<String>, url: impl Into<String>) -> Self {
        Self::new(label).with_server_url(url)
    }

    /// Use a service connector. It needs an [`authorization`](Self::authorization) token.
    #[must_use]
    pub fn connector(label: impl Into<String>, connector: McpConnector) -> Self {
        Self::new(label).with_connector_id(connector)
    }

    /// Use a server behind a Secure MCP Tunnel
    #[must_use]
    pub fn tunnel(label: impl Into<String>, tunnel_id: impl Into<String>) -> Self {
        Self::new(label).with_tunnel_id(tunnel_id)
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

/// Which MCP calls need approval before they run
#[derive(Debug, Clone, Ser, De)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum McpApproval {
    /// None
    Never,
    /// All
    Always,
    /// Depends on the tool
    #[serde(untagged)]
    Filter(McpApprovalFilter),
}

tool_config! {
    /// Approval rules per tool
    #[derive(Default)]
    McpApprovalFilter {
        value {
            /// Tools that always need approval
            always: McpToolFilter => with_always,
            /// Tools that never need approval
            never: McpToolFilter => with_never,
        }
    }
}

/// The MCP tools that the model may use
#[derive(Debug, Clone, Ser, De)]
#[serde(untagged)]
#[non_exhaustive]
pub enum McpAllowedTools {
    /// Tools by name
    Names(Vec<String>),
    /// Tools that match a filter
    Filter(McpToolFilter),
}

impl From<Vec<String>> for McpAllowedTools {
    fn from(names: Vec<String>) -> Self {
        Self::Names(names)
    }
}

impl From<McpToolFilter> for McpAllowedTools {
    fn from(filter: McpToolFilter) -> Self {
        Self::Filter(filter)
    }
}

tool_config! {
    /// Selects MCP tools
    #[derive(Default)]
    McpToolFilter {
        value {
            /// Names of the tools
            tool_names: Vec<String> => with_tool_names,
            /// Whether the tools only read data, going by their `readOnlyHint` annotation
            read_only: bool => with_read_only,
        }
    }
}
