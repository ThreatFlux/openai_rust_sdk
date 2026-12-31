//! Items a session produces: messages, reasoning, tool calls and subagent calls

use super::input::{
    AgentContent, ComputerUseRequest, ComputerUseResponse, ContentPart, MessagePhase,
};
use crate::models::shapes::{Unmodeled, string_enum};
use crate::{De, Ser};
use serde_json::{Map, Value};

string_enum! {
    /// The status of a tool call.
    pub enum ItemStatus {
        /// `in_progress`.
        InProgress = "in_progress",
        /// `completed`.
        Completed = "completed",
        /// `failed`.
        Failed = "failed",
        /// `incomplete`.
        Incomplete = "incomplete",
    }
}

string_enum! {
    /// The author of a session message.
    pub enum MessageRole {
        /// `user`.
        User = "user",
        /// `assistant`.
        Assistant = "assistant",
    }
}

/// An item associated with a session turn.
#[derive(Debug, Clone, Ser, De)]
#[serde(tag = "type")]
#[non_exhaustive]
pub enum SessionItem {
    /// A user or assistant message recorded in a session.
    #[serde(rename = "message")]
    Message(MessageItem),
    /// A reasoning item produced by the agent.
    #[serde(rename = "reasoning")]
    Reasoning(ReasoningItem),
    /// A function call produced by the agent.
    #[serde(rename = "function_call")]
    FunctionCall(FunctionCallItem),
    /// The result supplied for a function call.
    #[serde(rename = "function_call_output")]
    FunctionCallOutput(FunctionCallOutputItem),
    /// A message exchanged between agent threads.
    #[serde(rename = "agent_message")]
    AgentMessage(AgentMessageItem),
    /// A call to a tool on an MCP server.
    #[serde(rename = "mcp_call")]
    McpCall(McpCallItem),
    /// One execution of the platform-provided computer-use capability.
    #[serde(rename = "computer_use_call")]
    ComputerUseCall(ComputerUseCallItem),
    /// A credential-free history record of the emitted login request.
    #[serde(rename = "computer_use_approval_request")]
    ComputerUseApprovalRequest(ComputerUseApprovalRequestItem),
    /// A credential-free record of an admitted response, not proof of completion.
    #[serde(rename = "computer_use_approval_request_result")]
    ComputerUseApprovalRequestResult(ComputerUseApprovalResultItem),
    /// A web search call produced by the agent.
    #[serde(rename = "web_search_call")]
    WebSearchCall(WebSearchCallItem),
    /// A command execution produced by the agent.
    #[serde(rename = "command_execution")]
    CommandExecution(CommandExecutionItem),
    /// A request to spawn a subagent.
    #[serde(rename = "create_subagent_call")]
    CreateSubagentCall(SubagentCallItem),
    /// A request to send input to another agent.
    #[serde(rename = "send_subagent_input_call")]
    SendSubagentInputCall(SubagentCallItem),
    /// A request to resume a subagent.
    #[serde(rename = "resume_subagent_call")]
    ResumeSubagentCall(SubagentCallItem),
    /// A request to wait for one or more subagents.
    #[serde(rename = "wait_for_subagents_call")]
    WaitForSubagentsCall(SubagentCallItem),
    /// A request to interrupt a subagent's current turn. The subagent remains available.
    #[serde(rename = "interrupt_subagent_call")]
    InterruptSubagentCall(SubagentCallItem),
    /// A request to close a subagent.
    #[serde(rename = "close_subagent_call")]
    CloseSubagentCall(SubagentCallItem),
    /// A variant this SDK doesn't model, as received.
    #[serde(untagged)]
    Other(Unmodeled<Value>),
}

/// A user or assistant message recorded in a session.
#[derive(Debug, Clone, Ser, De)]
pub struct MessageItem {
    /// The ID of this item, or null for legacy user messages whose ID was not recorded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// The ID of the turn that contains this item.
    pub turn_id: String,
    /// The role of the message author.
    pub role: MessageRole,
    /// The content of the message. User messages contain input text or images; assistant
    /// messages contain output text.
    #[serde(default)]
    pub content: Vec<ContentPart>,
    /// The status of the message. User messages are always `completed`.
    pub status: ItemStatus,
    /// The phase of an assistant message. Null for user messages.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phase: Option<MessagePhase>,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

/// A reasoning item produced by the agent.
#[derive(Debug, Clone, Ser, De)]
pub struct ReasoningItem {
    /// The ID of the reasoning item.
    pub id: String,
    /// The ID of the turn that contains this item.
    pub turn_id: String,
    /// The reasoning summaries produced by the agent.
    #[serde(default)]
    pub summary: Vec<ContentPart>,
    /// The status of the reasoning item.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<ItemStatus>,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

/// A function call produced by the agent.
#[derive(Debug, Clone, Ser, De)]
pub struct FunctionCallItem {
    /// The ID of the function call item.
    pub id: String,
    /// The ID of the turn that contains this item.
    pub turn_id: String,
    /// The ID used to submit the function result.
    pub call_id: String,
    /// The name of the function to call.
    pub name: String,
    /// The arguments to pass to the function.
    pub arguments: Value,
    /// The status of the function call.
    pub status: ItemStatus,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

/// The result supplied for a function call.
#[derive(Debug, Clone, Ser, De)]
pub struct FunctionCallOutputItem {
    /// The ID of the function call output item.
    pub id: String,
    /// The ID of the turn that contains this item.
    pub turn_id: String,
    /// The ID of the function call that produced this output.
    pub call_id: String,
    /// The status of the function call.
    pub status: ItemStatus,
    /// The function result, if the call succeeded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output: Option<AgentContent>,
    /// The error message, if the call failed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

/// A message exchanged between agent threads.
#[derive(Debug, Clone, Ser, De)]
pub struct AgentMessageItem {
    /// The ID of the message.
    pub id: String,
    /// The ID of the turn that contains this item.
    pub turn_id: String,
    /// The ID or name of the sending agent.
    pub sender_agent_id: String,
    /// The ID or name of the receiving agent.
    pub recipient_agent_id: String,
    /// The content exchanged between the agents.
    #[serde(default)]
    pub content: Vec<ContentPart>,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

/// A call to a tool on an MCP server.
#[derive(Debug, Clone, Ser, De)]
pub struct McpCallItem {
    /// The ID of the MCP call item.
    pub id: String,
    /// The ID of the turn that contains this item.
    pub turn_id: String,
    /// The label of the MCP server.
    pub server_label: String,
    /// The name of the MCP tool.
    pub name: String,
    /// The arguments passed to the MCP tool.
    pub arguments: Value,
    /// The status of the MCP tool call.
    pub status: ItemStatus,
    /// The output returned by the MCP tool, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output: Option<Value>,
    /// The error returned by the MCP tool, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<Value>,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

/// One execution of the platform-provided computer-use capability.
#[derive(Debug, Clone, Ser, De)]
pub struct ComputerUseCallItem {
    /// The ID of the activity item.
    pub id: String,
    /// The ID of the turn that contains this item.
    pub turn_id: String,
    /// A model-generated description of the activity, when available.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// The execution status of the activity.
    pub status: ItemStatus,
    /// The last screenshot emitted by the model. Null when screenshot inclusion is disabled or
    /// the call emitted no screenshot.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output: Option<ComputerScreenshot>,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

/// A browser screenshot emitted by the model during computer use.
#[derive(Debug, Clone, Ser, De)]
pub struct ComputerScreenshot {
    /// The content type. Always `computer_screenshot`.
    #[serde(rename = "type")]
    pub type_field: String,
    /// The complete JPEG image as a base64 data URL.
    pub image_url: String,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

/// A credential-free history record of the emitted login request.
#[derive(Debug, Clone, Ser, De)]
pub struct ComputerUseApprovalRequestItem {
    /// ID of the turn.
    pub turn_id: String,
    /// ID of the request.
    pub request_id: String,
    /// What is asked for.
    pub request: ComputerUseRequest,
    /// The stable history item ID.
    pub id: String,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

/// A credential-free record of an admitted response, not proof of completion.
#[derive(Debug, Clone, Ser, De)]
pub struct ComputerUseApprovalResultItem {
    /// The stable history item ID.
    pub id: String,
    /// The ID of the turn that contains this item.
    pub turn_id: String,
    /// The registered request answered by this item.
    pub request_id: String,
    /// The admitted response, without submitted credential values.
    pub response: ComputerUseResponse,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

/// A web search call produced by the agent.
#[derive(Debug, Clone, Ser, De)]
pub struct WebSearchCallItem {
    /// The ID of the web search call.
    pub id: String,
    /// The ID of the turn that contains this item.
    pub turn_id: String,
    /// The status of the web search call.
    pub status: ItemStatus,
    /// The action performed by the web search tool.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action: Option<WebSearchAction>,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

/// An action performed by the web search tool.
#[derive(Debug, Clone, Ser, De)]
#[serde(tag = "type")]
#[non_exhaustive]
pub enum WebSearchAction {
    /// A search query or group of search queries.
    #[serde(rename = "search")]
    Search {
        /// The search query, when a single query was used.
        #[serde(default)]
        query: Option<String>,
        /// The search queries, when multiple queries were used.
        #[serde(default)]
        queries: Option<Vec<String>>,
    },
    /// Opens a web page.
    #[serde(rename = "open_page")]
    OpenPage {
        /// The URL of the page that was opened.
        #[serde(default)]
        url: Option<String>,
    },
    /// Finds text within a web page.
    #[serde(rename = "find_in_page")]
    FindInPage {
        /// The URL of the page that was searched.
        #[serde(default)]
        url: Option<String>,
        /// The text pattern that was searched for.
        #[serde(default)]
        pattern: Option<String>,
    },
    /// Another web search action.
    #[serde(rename = "other")]
    Unspecified,
    /// A variant this SDK doesn't model, as received.
    #[serde(untagged)]
    Other(Unmodeled<Value>),
}

/// A command execution produced by the agent.
#[derive(Debug, Clone, Ser, De)]
pub struct CommandExecutionItem {
    /// The ID of the command execution item.
    pub id: String,
    /// The ID of the turn that contains this item.
    pub turn_id: String,
    /// The command that was executed.
    pub command: String,
    /// The working directory used to execute the command.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cwd: Option<String>,
    /// The status of the command execution.
    pub status: ItemStatus,
    /// The command output, if available.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output: Option<String>,
    /// The process exit code, if the command completed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exit_code: Option<i64>,
    /// The command duration in milliseconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<u64>,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

/// A call that creates, messages, resumes, waits for, interrupts or closes a subagent. Which
/// agent fields are set depends on the call.
#[derive(Debug, Clone, Ser, De)]
pub struct SubagentCallItem {
    /// The ID of the tool call item.
    pub id: String,
    /// The ID of the turn that contains this item.
    pub turn_id: String,
    /// The status of the tool call.
    pub status: ItemStatus,
    /// The ID of the agent that requested the subagent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent_id: Option<String>,
    /// The task given to the spawned agent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content: Option<Vec<ContentPart>>,
    /// The model requested for the spawned agent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// The reasoning effort requested for the spawned agent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reasoning_effort: Option<String>,
    /// The ID of the agent sending the input.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sender_agent_id: Option<String>,
    /// The ID of the agent receiving the input.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recipient_agent_id: Option<String>,
    /// The IDs of the agents to wait for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recipient_agent_ids: Option<Vec<String>>,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}
