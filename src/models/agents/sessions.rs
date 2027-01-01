//! Agent sessions: creating, updating and reading them

use super::agent::{SessionAgent, SessionAgentConfig, UpdateSessionAgent};
use super::environments::{Environment, EnvironmentConfig};
use super::input::{AgentContent, ComputerUseRequest, SessionInput, SessionInputEvent};
use crate::models::shapes::{Change, Unmodeled, setters, string_enum};
use crate::{De, Ser};
use serde_json::{Map, Value};
use std::collections::HashMap;

string_enum! {
    /// Review applied to eligible actions in a session.
    pub enum SessionReview {
        /// `none`.
        None = "none",
        /// `auto_review`.
        AutoReview = "auto_review",
    }
}

string_enum! {
    /// The current status of a session.
    pub enum SessionStatus {
        /// `idle`.
        Idle = "idle",
        /// `in_progress`.
        InProgress = "in_progress",
        /// `requires_action`.
        RequiresAction = "requires_action",
        /// `failed`.
        Failed = "failed",
        /// `budget_reached`.
        BudgetReached = "budget_reached",
    }
}

string_enum! {
    /// Minimum lifetime for prompt cache entries written during the turn.
    pub enum PromptCacheTtl {
        /// `30m`.
        ThirtyMinutes = "30m",
        /// `12h`.
        TwelveHours = "12h",
    }
}

string_enum! {
    /// Cyber access program selected for a session.
    pub enum CyberAccessProgram {
        /// `standard`.
        Standard = "standard",
        /// `daybreak_blue`.
        DaybreakBlue = "daybreak_blue",
        /// `daybreak_red`.
        DaybreakRed = "daybreak_red",
    }
}

/// How long prompt caches of the session live.
#[derive(Debug, Clone, Default, Ser, De)]
#[non_exhaustive]
pub struct PromptCacheOptions {
    /// Minimum lifetime for new prompt cache entries. Defaults to 30 minutes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ttl: Option<PromptCacheTtl>,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

impl PromptCacheOptions {
    /// Start empty; every field is optional.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

setters! {
    PromptCacheOptions {
        with_ttl(ttl: PromptCacheTtl);
    }
}

/// Trusted-access programs the session runs under.
#[derive(Debug, Clone, Default, Ser, De)]
#[non_exhaustive]
pub struct AccessPrograms {
    /// Selects a cyber access program compatible with the model. Daybreak requires access to
    /// the selected tier. Omit to use the model default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cyber: Option<CyberAccessProgram>,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

impl AccessPrograms {
    /// Start empty; every field is optional.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

setters! {
    AccessPrograms {
        with_cyber(cyber: CyberAccessProgram);
    }
}

/// When an unused session expires.
#[derive(Debug, Clone, Ser, De)]
#[non_exhaustive]
pub struct SessionExpiration {
    /// Session timestamp from which to measure inactivity.
    pub anchor: String,
    /// Minutes of inactivity before the session expires.
    pub minutes: u64,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

impl SessionExpiration {
    /// Create it from the required fields.
    #[must_use]
    pub fn new(minutes: u64) -> Self {
        Self {
            anchor: "last_active_at".to_string(),
            minutes,
            extra: Unmodeled::default(),
        }
    }
}

/// Sets the session-wide limit without changing recorded spend.
#[derive(Debug, Clone, Default, Ser, De)]
#[non_exhaustive]
pub struct SessionBudget {
    /// Positive USD cents, or null to remove the limit.
    #[serde(default)]
    pub limit: Option<u64>,
    /// Best-effort recorded spend for the session, including its subagents, floored to whole
    /// USD cents. Null when unavailable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub consumed: Option<u64>,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

impl SessionBudget {
    /// Create it from the required fields.
    #[must_use]
    pub fn new(limit: Option<u64>) -> Self {
        Self {
            limit,
            ..Self::default()
        }
    }
}

setters! {
    SessionBudget {
        with_consumed(consumed: u64);
    }
}

/// Options for a Managed Agents session event stream.
#[derive(Debug, Clone, Default, Ser, De)]
#[non_exhaustive]
pub struct SessionStreamOptions {
    /// Whether to include obfuscation padding in events on this connection. Defaults to `true`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub include_obfuscation: Option<bool>,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

impl SessionStreamOptions {
    /// Start empty; every field is optional.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

setters! {
    SessionStreamOptions {
        with_include_obfuscation(include_obfuscation: bool);
    }
}

/// Parameters for creating a Managed Agents session.
#[derive(Debug, Clone, Default, Ser, De)]
#[non_exhaustive]
pub struct CreateAgentSessionRequest {
    /// An execution environment or template for this session. Omit to use the agent's default
    /// environment. When overriding that default inline with the same type, omitted or null
    /// fields keep their saved values.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub environment: Option<EnvironmentConfig>,
    /// Initial events may contain a set_outcome command, a message, or both in that order.
    /// Supply a message in either input or events, never both.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub events: Option<Vec<SessionInputEvent>>,
    /// Inactivity timeout. Send null to disable expiration. If session expiration is
    /// unavailable, omit this field. Even null is rejected.
    #[serde(default, skip_serializing_if = "Change::is_keep")]
    pub expires_after: Change<SessionExpiration>,
    /// Action review mode. Omit to use none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub review: Option<SessionReview>,
    /// Optional spending limit in USD cents. Omission or null creates an unlimited session.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spend_control: Option<SessionBudget>,
    /// Up to 16 string key-value pairs, with keys up to 64 and values up to 512 characters.
    /// Omission or null defaults to an empty map.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metadata: Option<HashMap<String, String>>,
    /// Pass an inline agent with a model, overrides alongside `agent_id`, or an edited agent
    /// returned by GET. Changes apply only to this session.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<SessionAgentConfig>,
    /// The ID of an agent saved in your project or published by OpenAI. Omit `agent` to use its
    /// settings unchanged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent_id: Option<String>,
    /// The IDs of vaults made available to the session.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vault_ids: Option<Vec<String>>,
    /// Initial input to submit when the session is created. A string is shorthand for a single
    /// user message.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input: Option<SessionInput>,
    /// Cyber access program for all turns in this session. Omit to use the model default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub access_programs: Option<AccessPrograms>,
    /// Default prompt cache lifetime for turns in this session. Omit to use the model default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt_cache_options: Option<PromptCacheOptions>,
    /// Whether to stream session events as server-sent events. Defaults to `false`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stream: Option<bool>,
    /// Options for the event stream. Only allowed when `stream` is `true`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stream_options: Option<SessionStreamOptions>,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

impl CreateAgentSessionRequest {
    /// Start empty; every field is optional.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

setters! {
    CreateAgentSessionRequest {
        with_environment(environment: EnvironmentConfig);
        with_events(events: Vec<SessionInputEvent>);
        nullable with_expires_after clear_expires_after(expires_after: SessionExpiration);
        with_review(review: SessionReview);
        with_spend_control(spend_control: SessionBudget);
        with_metadata(metadata: HashMap<String, String>);
        with_agent(agent: SessionAgentConfig);
        with_agent_id(agent_id: into String);
        with_vault_ids(vault_ids: Vec<String>);
        with_input(input: into SessionInput);
        with_access_programs(access_programs: AccessPrograms);
        with_prompt_cache_options(prompt_cache_options: PromptCacheOptions);
        with_stream(stream: bool);
        with_stream_options(stream_options: SessionStreamOptions);
    }
}

/// Fields to update on an existing session.
#[derive(Debug, Clone, Default, Ser)]
#[non_exhaustive]
pub struct UpdateAgentSessionRequest {
    /// Inactivity timeout. Send null to disable expiration. If session expiration is
    /// unavailable, omit this field. Even null is rejected.
    #[serde(skip_serializing_if = "Change::is_keep")]
    pub expires_after: Change<SessionExpiration>,
    /// Cyber program for subsequent turns. Send null to restore the model default.
    #[serde(skip_serializing_if = "Change::is_keep")]
    pub access_programs: Change<AccessPrograms>,
    /// Default prompt cache lifetime for future turns. Send null to clear the session default.
    #[serde(skip_serializing_if = "Change::is_keep")]
    pub prompt_cache_options: Change<PromptCacheOptions>,
    /// Replaces the session's referenced vaults. Omit to retain them; null or [] clears them.
    #[serde(skip_serializing_if = "Change::is_keep")]
    pub vault_ids: Change<Vec<String>>,
    /// Default action review for new root turns. Existing turns and their subagents keep their
    /// review mode.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub review: Option<SessionReview>,
    /// Omit to retain the limit; null or a null limit removes it without resetting spend.
    #[serde(skip_serializing_if = "Change::is_keep")]
    pub spend_control: Change<SessionBudget>,
    /// Agent settings to update on this session. Omitted fields stay unchanged.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent: Option<UpdateSessionAgent>,
    /// Replaces all metadata. Omit to leave unchanged, or pass null or {} to clear it. Up to 16
    /// string key-value pairs, with keys up to 64 and values up to 512 characters.
    #[serde(skip_serializing_if = "Change::is_keep")]
    pub metadata: Change<HashMap<String, String>>,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

impl UpdateAgentSessionRequest {
    /// Start empty; every field is optional.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

setters! {
    UpdateAgentSessionRequest {
        nullable with_expires_after clear_expires_after(expires_after: SessionExpiration);
        nullable with_access_programs clear_access_programs(access_programs: AccessPrograms);
        nullable with_prompt_cache_options clear_prompt_cache_options(prompt_cache_options: PromptCacheOptions);
        nullable with_vault_ids clear_vault_ids(vault_ids: Vec<String>);
        with_review(review: SessionReview);
        nullable with_spend_control clear_spend_control(spend_control: SessionBudget);
        with_agent(agent: UpdateSessionAgent);
        nullable with_metadata clear_metadata(metadata: HashMap<String, String>);
    }
}

/// Recorded token usage for a session or turn. Usage is best effort and may change.
#[derive(Debug, Clone, Ser, De)]
pub struct TokenUsage {
    /// The number of input tokens used by the agent.
    pub input_tokens: u64,
    /// A breakdown of the agent's input token usage.
    pub input_tokens_details: InputTokenDetails,
    /// The number of output tokens generated by the agent.
    pub output_tokens: u64,
    /// A breakdown of the agent's output token usage.
    pub output_tokens_details: OutputTokenDetails,
    /// The total number of input and output tokens used by the agent.
    pub total_tokens: u64,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

/// A breakdown of input token usage for a session or turn.
#[derive(Debug, Clone, Ser, De)]
pub struct InputTokenDetails {
    /// The number of input tokens retrieved from the prompt cache.
    pub cached_tokens: u64,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

/// A breakdown of output token usage for a session or turn.
#[derive(Debug, Clone, Ser, De)]
pub struct OutputTokenDetails {
    /// The number of output tokens used for reasoning.
    pub reasoning_tokens: u64,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

/// The outcome a session is working towards.
#[derive(Debug, Clone, Ser, De)]
pub struct SessionOutcome {
    /// ID of the outcome.
    pub id: String,
    /// Model that evaluates the outcome.
    pub model: String,
    /// What the outcome asks for.
    pub input: AgentContent,
    /// How many evaluation rounds are allowed.
    pub max_iterations: u64,
    /// How many evaluation rounds are left.
    pub remaining_iterations: u64,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

/// An action that must be completed before a session can continue.
#[derive(Debug, Clone, Ser, De)]
#[serde(tag = "type")]
#[non_exhaustive]
pub enum RequiredAction {
    /// Respond to an MCP tool-call approval request.
    #[serde(rename = "mcp_approval_request")]
    McpApprovalRequest(McpApprovalAction),
    /// Respond to a computer-use request.
    #[serde(rename = "computer_use_approval_request")]
    ComputerUseApprovalRequest {
        /// The turn that requested approval.
        turn_id: String,
        /// The registered request ID to echo when responding.
        request_id: String,
        /// The information needed to render the request.
        request: ComputerUseRequest,
    },
    /// Run a function tool and submit its result.
    #[serde(rename = "function_call")]
    FunctionCall(FunctionCallAction),
    /// Reconnect a session environment.
    #[serde(rename = "environment_connection")]
    EnvironmentConnection {
        /// The ID of the environment to reconnect.
        environment_id: String,
    },
    /// A variant this SDK doesn't model, as received.
    #[serde(untagged)]
    Other(Unmodeled<Value>),
}

/// Respond to an MCP tool-call approval request.
#[derive(Debug, Clone, Ser, De)]
pub struct McpApprovalAction {
    /// The turn that requested approval.
    pub turn_id: String,
    /// The opaque approval ID to echo when responding.
    pub request_id: String,
    /// The MCP tool call to approve or deny.
    pub request: McpToolCallRequest,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

/// An MCP tool call that waits for approval.
#[derive(Debug, Clone, Ser, De)]
pub struct McpToolCallRequest {
    /// The type of the object. Always `mcp_tool_call`.
    #[serde(rename = "type")]
    pub type_field: String,
    /// Label of the MCP server.
    pub server_label: String,
    /// The tool name, or null when CCA does not provide it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The tool arguments as JSON, or null when CCA does not provide them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arguments: Option<Value>,
    /// Text that explains the request.
    pub message: String,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

/// Run a function tool and submit its result.
#[derive(Debug, Clone, Ser, De)]
pub struct FunctionCallAction {
    /// The ID of the turn that requested the function call.
    pub turn_id: String,
    /// The ID to include when submitting the function result.
    pub call_id: String,
    /// The function name.
    pub name: String,
    /// The arguments supplied by the model.
    pub arguments: Value,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

/// A Managed Agents session.
#[derive(Debug, Clone, Ser, De)]
pub struct AgentSession {
    /// The outcome configured by input events, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outcome: Option<SessionOutcome>,
    /// Access programs explicitly selected for this session. Omitted when the session uses the
    /// model default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub access_programs: Option<AccessPrograms>,
    /// Default prompt cache lifetime for turns in this session, when configured.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt_cache_options: Option<PromptCacheOptions>,
    /// Review applied to eligible actions in this session. Omission means none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub review: Option<SessionReview>,
    /// Spending limit and best-effort consumption, in USD cents. The limit is null for an
    /// unlimited session. Consumption is null when unavailable.
    pub spend_control: SessionBudget,
    /// Custom string key-value pairs attached to the session.
    #[serde(default)]
    pub metadata: HashMap<String, String>,
    /// The ID of the session.
    pub id: String,
    /// The object type. Always `agent.session`.
    pub object: String,
    /// The Unix timestamp, in seconds, when the session was created.
    pub created_at: u64,
    /// The Unix timestamp, in seconds, when the session was last active.
    pub last_active_at: u64,
    /// Inactivity timeout, or null if the session does not expire.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_after: Option<SessionExpiration>,
    /// The current status of the session.
    pub status: SessionStatus,
    /// Actions that must be completed before the session can continue.
    #[serde(default)]
    pub required_actions: Vec<RequiredAction>,
    /// The error that caused the session to fail, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// The agent running in the session.
    pub agent: SessionAgent,
    /// The execution environment for the session.
    pub environment: Environment,
    /// The IDs of vaults made available to the session.
    #[serde(default)]
    pub vault_ids: Vec<String>,
    /// Best-effort token usage for the session, including its subagents, or null if unknown.
    /// Recorded usage may change.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage: Option<TokenUsage>,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}
