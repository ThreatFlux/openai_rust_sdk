//! Tool choice settings

use crate::models::shapes::{Unmodeled, string_enum};
use crate::{De, Ser};
use serde_json::Value;

/// Which tools the model may or must use
#[derive(Debug, Clone, Default, Ser, De)]
#[serde(rename_all = "lowercase")]
#[non_exhaustive]
pub enum EnhancedToolChoice {
    /// Let the model decide whether to use tools
    #[default]
    Auto,

    /// Force the model to use tools
    Required,

    /// Prevent the model from using tools
    None,

    /// Limit the model to some of the tools
    #[serde(untagged)]
    AllowedTools(AllowedToolsChoice),

    /// Force the model to use an MCP server
    #[serde(untagged)]
    Mcp(McpToolChoice),

    /// Force the model to use a specific tool
    #[serde(untagged)]
    Specific(SpecificToolChoice),

    /// A choice that this SDK doesn't model, sent as it is
    #[serde(untagged)]
    Other(Unmodeled<Value>),
}

impl From<ToolReference> for EnhancedToolChoice {
    fn from(tool: ToolReference) -> Self {
        match tool {
            ToolReference::Mcp(tool) => Self::Mcp(tool),
            ToolReference::Tool(tool) => Self::Specific(tool),
            ToolReference::Other(tool) => Self::Other(tool),
        }
    }
}

impl EnhancedToolChoice {
    /// Force a call of this function
    #[must_use]
    pub fn function(name: impl Into<String>) -> Self {
        ToolReference::function(name).into()
    }

    /// Force a call of this custom tool
    #[must_use]
    pub fn custom(name: impl Into<String>) -> Self {
        ToolReference::custom(name).into()
    }

    /// Force the use of this MCP server
    #[must_use]
    pub fn mcp(server_label: impl Into<String>) -> Self {
        ToolReference::mcp(server_label).into()
    }

    /// Force a call of one tool of an MCP server
    #[must_use]
    pub fn mcp_tool(server_label: impl Into<String>, name: impl Into<String>) -> Self {
        ToolReference::mcp_tool(server_label, name).into()
    }

    /// Force the use of a built-in tool
    #[must_use]
    pub fn hosted(tool: HostedTool) -> Self {
        ToolReference::hosted(tool).into()
    }

    /// Limit the model to these tools. They must also be among the request's tools.
    #[must_use]
    pub const fn allowed_tools(mode: AllowedToolsMode, tools: Vec<ToolReference>) -> Self {
        Self::AllowedTools(AllowedToolsChoice { mode, tools })
    }
}

/// A specific tool, by type and name
#[derive(Debug, Clone, PartialEq, Eq, Ser, De)]
pub struct SpecificToolChoice {
    /// Type of the tool
    #[serde(rename = "type")]
    pub tool_type: String,

    /// Name of the tool, for functions and custom tools
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

/// An MCP server, or one of its tools
#[derive(Debug, Clone, PartialEq, Eq, Ser, De)]
#[serde(tag = "type", rename = "mcp")]
#[non_exhaustive]
pub struct McpToolChoice {
    /// Label of the server
    pub server_label: String,

    /// Name of one of its tools
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

/// Limits the model to some of the request's tools
#[derive(Debug, Clone, Ser, De)]
#[serde(tag = "type", rename = "allowed_tools")]
#[non_exhaustive]
pub struct AllowedToolsChoice {
    /// Whether the model must call one of the tools
    pub mode: AllowedToolsMode,
    /// The tools
    pub tools: Vec<ToolReference>,
}

string_enum! {
    /// Whether the model must call one of the allowed tools
    pub enum AllowedToolsMode {
        /// The model may also answer without them
        Auto = "auto",
        /// The model must call one or more of them
        Required = "required",
    }

    /// Built-in tools that a tool choice can name
    pub enum HostedTool {
        /// File search
        FileSearch = "file_search",
        /// Web search preview
        WebSearchPreview = "web_search_preview",
        /// Web search preview of 11 March 2025
        WebSearchPreview20250311 = "web_search_preview_2025_03_11",
        /// Computer
        Computer = "computer",
        /// Computer use
        ComputerUse = "computer_use",
        /// Computer use preview
        ComputerUsePreview = "computer_use_preview",
        /// Image generation
        ImageGeneration = "image_generation",
        /// Code interpreter
        CodeInterpreter = "code_interpreter",
        /// Programmatic tool calling
        ProgrammaticToolCalling = "programmatic_tool_calling",
        /// Apply patch
        ApplyPatch = "apply_patch",
        /// Shell
        Shell = "shell",
    }
}

/// Points at one of the request's tools
#[derive(Debug, Clone, PartialEq, Eq, Ser, De)]
#[serde(untagged)]
#[non_exhaustive]
pub enum ToolReference {
    /// An MCP server, or one of its tools
    Mcp(McpToolChoice),
    /// Any other tool, by type and name
    Tool(SpecificToolChoice),
    /// A reference that this SDK doesn't model
    Other(Unmodeled<Value>),
}

impl ToolReference {
    /// A tool by type and name
    fn tool(tool_type: impl Into<String>, name: Option<String>) -> Self {
        Self::Tool(SpecificToolChoice {
            tool_type: tool_type.into(),
            name,
        })
    }

    /// A function
    #[must_use]
    pub fn function(name: impl Into<String>) -> Self {
        Self::tool("function", Some(name.into()))
    }

    /// A custom tool
    #[must_use]
    pub fn custom(name: impl Into<String>) -> Self {
        Self::tool("custom", Some(name.into()))
    }

    /// A built-in tool
    #[must_use]
    #[allow(clippy::needless_pass_by_value)]
    pub fn hosted(tool: HostedTool) -> Self {
        Self::tool(tool.as_str(), None)
    }

    /// All tools of an MCP server
    #[must_use]
    pub fn mcp(server_label: impl Into<String>) -> Self {
        Self::Mcp(McpToolChoice {
            server_label: server_label.into(),
            name: None,
        })
    }

    /// One tool of an MCP server
    #[must_use]
    pub fn mcp_tool(server_label: impl Into<String>, name: impl Into<String>) -> Self {
        Self::Mcp(McpToolChoice {
            server_label: server_label.into(),
            name: Some(name.into()),
        })
    }
}
