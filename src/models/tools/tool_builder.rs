//! Main factory for creating tool configurations

use super::{
    CodeInterpreterBuilder, ComputerEnvironment, ComputerUsePreviewConfig, EnhancedTool,
    FileSearchBuilder, FunctionBuilder, ImageGenerationToolBuilder, McpBuilder, McpConnector,
    WebSearchBuilder,
};

/// Builder for creating tool configurations
pub struct ToolBuilder;

impl ToolBuilder {
    /// Create a simple web search tool
    #[must_use]
    pub fn web_search() -> EnhancedTool {
        EnhancedTool::WebSearchPreview
    }

    /// Create an advanced web search tool with configuration
    #[must_use]
    pub fn web_search_advanced() -> WebSearchBuilder {
        WebSearchBuilder::new()
    }

    /// Create a file search tool
    #[must_use]
    pub fn file_search(vector_store_ids: Vec<String>) -> FileSearchBuilder {
        FileSearchBuilder::new(vector_store_ids)
    }

    /// Create a function tool
    pub fn function(name: impl Into<String>, description: impl Into<String>) -> FunctionBuilder {
        FunctionBuilder::new(name, description)
    }

    /// Create an MCP server tool
    pub fn mcp(server_label: impl Into<String>, server_url: impl Into<String>) -> McpBuilder {
        McpBuilder::new(server_label, server_url)
    }

    /// Create a tool for a service connector
    pub fn mcp_connector(server_label: impl Into<String>, connector: McpConnector) -> McpBuilder {
        McpBuilder::connector(server_label, connector)
    }

    /// Create a tool for an MCP server behind a Secure MCP Tunnel
    pub fn mcp_tunnel(server_label: impl Into<String>, tunnel_id: impl Into<String>) -> McpBuilder {
        McpBuilder::tunnel(server_label, tunnel_id)
    }

    /// Create an image generation tool
    #[must_use]
    pub fn image_generation() -> ImageGenerationToolBuilder {
        ImageGenerationToolBuilder::new()
    }

    /// Create a code interpreter tool
    #[must_use]
    pub fn code_interpreter() -> CodeInterpreterBuilder {
        CodeInterpreterBuilder::new()
    }

    /// Create a computer tool
    #[must_use]
    pub const fn computer() -> EnhancedTool {
        EnhancedTool::Computer
    }

    /// Create the older computer tool, for models that don't know the `computer` tool
    #[must_use]
    pub fn computer_use_preview(
        environment: ComputerEnvironment,
        display_width: u32,
        display_height: u32,
    ) -> EnhancedTool {
        EnhancedTool::ComputerUsePreview(ComputerUsePreviewConfig {
            environment,
            display_width,
            display_height,
        })
    }
}
