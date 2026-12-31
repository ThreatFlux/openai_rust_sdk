//! Core tool types and enumerations

use super::{
    CodeInterpreterConfig, ComputerUsePreviewConfig, FileSearchConfig, FunctionTool,
    ImageGenerationConfig, McpTool, ShellEnvironment, WebSearchConfig, WebSearchPreviewConfig,
};
use crate::models::shapes::{Unmodeled, setters, string_enum};
use crate::{De, Ser};
use serde_json::Value;

/// Whether tool search is executed by OpenAI or by the client.
#[derive(Debug, Clone, Copy, Default, Ser, De, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ToolSearchExecution {
    /// OpenAI performs the tool search.
    #[default]
    Server,
    /// The client performs the tool search.
    Client,
}

/// Configuration for the hosted/client tool-search capability.
#[derive(Debug, Clone, Default, Ser, De)]
pub struct ToolSearchConfig {
    /// Execution location for tool search.
    #[serde(default)]
    pub execution: ToolSearchExecution,
    /// Description shown to the model for client execution.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Parameter schema for client-executed searches.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parameters: Option<Value>,
}

impl ToolSearchConfig {
    /// Let OpenAI search the deferred tools
    #[must_use]
    pub fn server() -> Self {
        Self::default()
    }

    /// Search in your own code, with arguments that match `parameters`
    #[must_use]
    pub fn client(description: impl Into<String>, parameters: Value) -> Self {
        Self {
            execution: ToolSearchExecution::Client,
            description: Some(description.into()),
            parameters: Some(parameters),
        }
    }
}

/// Caller context allowed to invoke a callable tool.
#[derive(Debug, Clone, Copy, Ser, De, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum AllowedToolCaller {
    /// Direct model invocation.
    Direct,
    /// Invocation from programmatic tool calling.
    Programmatic,
}

/// Configuration for the shell tool.
#[derive(Debug, Clone, Ser, De, Default)]
pub struct ShellToolConfig {
    /// Where commands run, see [`ShellEnvironment`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub environment: Option<Unmodeled<Value>>,
    /// Invocation contexts allowed by the tool.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub allowed_callers: Option<Vec<AllowedToolCaller>>,
}

impl ShellToolConfig {
    /// Run commands in this environment
    #[must_use]
    pub fn new(environment: ShellEnvironment) -> Self {
        Self {
            environment: Some(Value::from(environment).into()),
            allowed_callers: None,
        }
    }
}

/// Configuration for the apply-patch tool.
#[derive(Debug, Clone, Ser, De, Default)]
pub struct ApplyPatchToolConfig {
    /// Invocation contexts allowed by the tool.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub allowed_callers: Option<Vec<AllowedToolCaller>>,
}

/// Configuration for a custom text/grammar tool.
#[derive(Debug, Clone, Ser, De)]
pub struct CustomToolConfig {
    /// Name used to identify the custom tool.
    pub name: String,
    /// Optional model-facing description.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Text or grammar input format, see [`CustomToolFormat`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub format: Option<Value>,
    /// Whether the model may go on before it gets the output.
    #[serde(rename = "async", default, skip_serializing_if = "Option::is_none")]
    pub is_async: Option<bool>,
    /// Whether this tool is discovered through tool search.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub defer_loading: Option<bool>,
    /// Invocation contexts allowed by the tool.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub allowed_callers: Option<Vec<AllowedToolCaller>>,
}

impl CustomToolConfig {
    /// Create a tool that takes any text
    #[must_use]
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            description: None,
            format: None,
            is_async: None,
            defer_loading: None,
            allowed_callers: None,
        }
    }
}

/// The input that a custom tool takes
#[derive(Debug, Clone, PartialEq, Eq, Ser, De)]
#[serde(tag = "type", rename_all = "snake_case")]
#[non_exhaustive]
pub enum CustomToolFormat {
    /// Any text
    Text,
    /// Text that matches a grammar
    Grammar {
        /// Syntax of the grammar
        syntax: GrammarSyntax,
        /// The grammar
        definition: String,
    },
}

string_enum! {
    /// Syntax of a grammar
    pub enum GrammarSyntax {
        /// Lark
        Lark = "lark",
        /// Regular expression
        Regex = "regex",
    }
}

impl From<CustomToolFormat> for Value {
    fn from(format: CustomToolFormat) -> Self {
        to_json(&format)
    }
}

/// Encode a tool setting. This can't fail, as they hold no maps with non-string keys.
pub(super) fn to_json<T: serde::Serialize>(setting: &T) -> Value {
    serde_json::to_value(setting).expect("tool settings are plain JSON")
}

/// A namespace grouping function or custom tools.
#[derive(Debug, Clone, Ser, De)]
pub struct NamespaceToolConfig {
    /// Namespace used in tool calls.
    pub name: String,
    /// Description shown to the model.
    pub description: String,
    /// Function/custom tools in this namespace.
    pub tools: Vec<Value>,
}

impl NamespaceToolConfig {
    /// Create an empty namespace
    #[must_use]
    pub fn new(name: impl Into<String>, description: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            description: description.into(),
            tools: Vec::new(),
        }
    }

    /// Add a function
    #[must_use]
    pub fn with_function(mut self, function: FunctionTool) -> Self {
        self.tools.push(to_json(&EnhancedTool::Function(function)));
        self
    }

    /// Add a custom tool
    #[must_use]
    pub fn with_custom_tool(mut self, tool: CustomToolConfig) -> Self {
        self.tools.push(to_json(&EnhancedTool::Custom(tool)));
        self
    }
}

/// Settings of the tool that reads videos
#[derive(Debug, Clone, PartialEq, Eq, Ser, De)]
#[non_exhaustive]
pub struct VideoReadConfig {
    /// Where videos are read
    pub execution: VideoExecution,
}

impl VideoReadConfig {
    /// Read videos here
    #[must_use]
    pub const fn new(execution: VideoExecution) -> Self {
        Self { execution }
    }
}

string_enum! {
    /// Where videos are read
    pub enum VideoExecution {
        /// In your own code
        Client = "client",
        /// By OpenAI
        Server = "server",
    }
}

setters! {
    ShellToolConfig {
        with_allowed_callers(allowed_callers: Vec<AllowedToolCaller>);
    }
}

setters! {
    ApplyPatchToolConfig {
        with_allowed_callers(allowed_callers: Vec<AllowedToolCaller>);
    }
}

setters! {
    CustomToolConfig {
        with_description(description: into String);
        with_format(format: into Value);
        with_async(is_async: bool);
        with_defer_loading(defer_loading: bool);
        with_allowed_callers(allowed_callers: Vec<AllowedToolCaller>);
    }
}

/// A tool that the model may use
#[derive(Debug, Clone, Ser, De)]
#[serde(tag = "type", rename_all = "snake_case")]
#[non_exhaustive]
pub enum EnhancedTool {
    /// The older web search tool, without settings
    #[serde(skip_deserializing)]
    WebSearchPreview,

    /// The older web search tool, with settings. Decoding always gives this variant.
    #[serde(rename = "web_search_preview")]
    WebSearchPreviewWith(WebSearchPreviewConfig),

    /// The older web search tool as of 11 March 2025
    #[serde(rename = "web_search_preview_2025_03_11")]
    WebSearchPreview20250311(WebSearchPreviewConfig),

    /// Searches the web
    WebSearch(WebSearchConfig),

    /// The web search tool as of 26 August 2025
    #[serde(rename = "web_search_2025_08_26")]
    WebSearch20250826(WebSearchConfig),

    /// Searches vector stores
    FileSearch(FileSearchConfig),

    /// Calls a function in your code
    Function(FunctionTool),

    /// Uses an MCP server
    Mcp(McpTool),

    /// Generates images
    ImageGeneration(ImageGenerationConfig),

    /// Runs Python in a container
    CodeInterpreter(CodeInterpreterConfig),

    /// Controls a computer
    Computer,

    /// The older computer tool
    ComputerUsePreview(ComputerUsePreviewConfig),

    /// Tells the time
    Clock,

    /// Reads videos
    VideoRead(VideoReadConfig),

    /// Search deferred tools on the server or client.
    ToolSearch(ToolSearchConfig),

    /// Allow the model to invoke tools programmatically.
    ProgrammaticToolCalling,

    /// Execute shell commands in the local environment.
    LocalShell,

    /// Execute shell commands in a configured environment.
    Shell(ShellToolConfig),

    /// Create, update, or delete files with unified patches.
    ApplyPatch(ApplyPatchToolConfig),

    /// A custom text or grammar tool.
    Custom(CustomToolConfig),

    /// Group function or custom tools under a namespace.
    Namespace(NamespaceToolConfig),

    /// A tool that this SDK doesn't model, sent as it is
    #[serde(untagged)]
    Raw(Unmodeled<Value>),
}
