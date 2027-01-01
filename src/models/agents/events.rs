//! Typed events of an agent session stream

use super::environments::EnvironmentStatus;
use super::input::ContentPart;
use super::items::SessionItem;
use super::sessions::{AgentSession, TokenUsage};
use super::turns::{OutcomeEvaluation, Subagent, Turn};
use crate::models::shapes::Unmodeled;
use crate::{De, Ser};
use serde_json::{Map, Value};

/// An event emitted by a Managed Agents session.
#[derive(Debug, Clone, Ser, De)]
#[serde(tag = "type")]
#[non_exhaustive]
pub enum AgentSessionEvent {
    /// The outcome is available for evaluation lookups, even before the first turn.
    #[serde(rename = "agent.session.outcome.set")]
    OutcomeSet(OutcomeChange),
    /// The outcome removed by a clear_outcome command.
    #[serde(rename = "agent.session.outcome.cleared")]
    OutcomeCleared(OutcomeChange),
    /// Emitted when an outcome evaluation starts.
    #[serde(rename = "agent.session.outcome.evaluation.started")]
    OutcomeEvaluationStarted(OutcomeEvaluationChange),
    /// Emitted while an outcome evaluation runs.
    #[serde(rename = "agent.session.outcome.evaluation.heartbeat")]
    OutcomeEvaluationHeartbeat(OutcomeEvaluationChange),
    /// Emitted when an outcome evaluation completes.
    #[serde(rename = "agent.session.outcome.evaluation.completed")]
    OutcomeEvaluationCompleted(OutcomeEvaluationChange),
    /// Emitted when an outcome evaluation fails.
    #[serde(rename = "agent.session.outcome.evaluation.failed")]
    OutcomeEvaluationFailed(OutcomeEvaluationChange),
    /// Emitted when an outcome evaluation is interrupted.
    #[serde(rename = "agent.session.outcome.evaluation.interrupted")]
    OutcomeEvaluationInterrupted(OutcomeEvaluationChange),
    /// Emitted when a turn or session fails.
    #[serde(rename = "error")]
    Error(SessionErrorEvent),
    /// Emitted when recorded spend crosses an OpenAI-defined percentage of the session limit. A
    /// jump across several thresholds emits only the highest newly crossed threshold.
    #[serde(rename = "agent.session.budget_consumed_percentage")]
    BudgetConsumedPercentage(BudgetConsumed),
    /// Emitted when a hosted session environment is ready to connect.
    #[serde(rename = "agent.session.environment.ready")]
    EnvironmentReady(EnvironmentChange),
    /// Emitted after an idle hosted session environment is checkpointed and stopped.
    #[serde(rename = "agent.session.environment.suspended")]
    EnvironmentSuspended(EnvironmentChange),
    /// Emitted after a suspended hosted session environment and its checkpoint expire.
    #[serde(rename = "agent.session.environment.expired")]
    EnvironmentExpired(EnvironmentChange),
    /// Emitted after a hosted sandbox is replaced. Conversation history survives; changes to
    /// the previous sandbox's files and processes do not.
    #[serde(rename = "agent.session.environment.reset")]
    EnvironmentReset(EnvironmentReset),
    /// Emitted when command execution produces an output delta.
    #[serde(rename = "agent.output.command_execution_output.delta")]
    CommandOutputDelta(CommandOutputDelta),
    /// Emitted when a session is created.
    #[serde(rename = "agent.session.created")]
    Created(SessionChange),
    /// Emitted when a turn is created.
    #[serde(rename = "agent.session.turn.created")]
    TurnCreated(TurnChange),
    /// Emitted when a turn starts running.
    #[serde(rename = "agent.session.turn.in_progress")]
    TurnInProgress(TurnChange),
    /// Emitted when a turn completes.
    #[serde(rename = "agent.session.turn.completed")]
    TurnCompleted(TurnChange),
    /// Emitted when a turn fails.
    #[serde(rename = "agent.session.turn.failed")]
    TurnFailed(TurnChange),
    /// Emitted when a turn is cancelled.
    #[serde(rename = "agent.session.turn.cancelled")]
    TurnCancelled(TurnChange),
    /// Emitted when an item is added to a turn.
    #[serde(rename = "agent.session.turn.item.added")]
    TurnItemAdded(ItemChange),
    /// Emitted before the stream closes when the session expires.
    #[serde(rename = "agent.session.expired")]
    Expired(SessionChange),
    /// Emitted when a session becomes idle.
    #[serde(rename = "agent.session.idle")]
    Idle(SessionChange),
    /// Emitted when a session pauses because its spending limit was reached.
    #[serde(rename = "agent.session.budget_reached")]
    BudgetReached(SessionChange),
    /// Emitted when a session starts processing a turn.
    #[serde(rename = "agent.session.in_progress")]
    InProgress(SessionChange),
    /// Emitted when a session is waiting for one or more required actions.
    #[serde(rename = "agent.session.requires_action")]
    RequiresAction(SessionChange),
    /// Emitted when a session fails.
    #[serde(rename = "agent.session.failed")]
    Failed(SessionChange),
    /// Emitted while a session environment is being prepared.
    #[serde(rename = "agent.session.environment.pending")]
    EnvironmentPending(EnvironmentChange),
    /// Emitted when a session environment connects.
    #[serde(rename = "agent.session.environment.connected")]
    EnvironmentConnected(EnvironmentChange),
    /// Emitted when a session environment disconnects.
    #[serde(rename = "agent.session.environment.disconnected")]
    EnvironmentDisconnected(EnvironmentChange),
    /// Emitted when a session environment fails.
    #[serde(rename = "agent.session.environment.failed")]
    EnvironmentFailed(EnvironmentChange),
    /// Emitted when a subagent is created.
    #[serde(rename = "agent.session.subagent.created")]
    SubagentCreated(SubagentChange),
    /// Emitted when a closed subagent successfully resumes.
    #[serde(rename = "agent.session.subagent.active")]
    SubagentActive(SubagentChange),
    /// Emitted when a subagent is closed.
    #[serde(rename = "agent.session.subagent.closed")]
    SubagentClosed(SubagentChange),
    /// Emitted when an output item is complete.
    #[serde(rename = "agent.session.turn.item.done")]
    TurnItemDone(ItemChange),
    /// Emitted when an output text content part is added.
    #[serde(rename = "agent.session.turn.content_part.added")]
    TurnContentPartAdded(ContentPartChange),
    /// Emitted when an output content part is complete.
    #[serde(rename = "agent.session.turn.content_part.done")]
    TurnContentPartDone(ContentPartChange),
    /// Emitted when text is appended to an output text content part.
    #[serde(rename = "agent.session.turn.output_text.delta")]
    TurnOutputTextDelta(TextDelta),
    /// Emitted when an output text content part is complete.
    #[serde(rename = "agent.session.turn.output_text.done")]
    TurnOutputTextDone(TextDone),
    /// Emitted when a reasoning summary content part is added.
    #[serde(rename = "agent.session.turn.reasoning_summary_part.added")]
    TurnReasoningSummaryPartAdded(SummaryPartChange),
    /// Emitted when a reasoning summary part is complete.
    #[serde(rename = "agent.session.turn.reasoning_summary_part.done")]
    TurnReasoningSummaryPartDone(SummaryPartChange),
    /// Emitted when text is appended to a reasoning summary.
    #[serde(rename = "agent.session.turn.reasoning_summary_text.delta")]
    TurnReasoningSummaryTextDelta(TextDelta),
    /// Emitted when a reasoning summary content part is complete.
    #[serde(rename = "agent.session.turn.reasoning_summary_text.done")]
    TurnReasoningSummaryTextDone(TextDone),
    /// A variant this SDK doesn't model, as received.
    #[serde(untagged)]
    Other(Unmodeled<Value>),
}

/// The session's outcome was set or cleared.
#[derive(Debug, Clone, Ser, De)]
pub struct OutcomeChange {
    /// ID of the event.
    pub event_id: String,
    /// ID of the session.
    pub session_id: String,
    /// ID of the outcome.
    pub outcome_id: String,
    /// Random alphanumeric padding. Present when stream obfuscation is enabled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub obfuscation: Option<String>,
}

/// Progress of an outcome evaluation.
#[derive(Debug, Clone, Ser, De)]
pub struct OutcomeEvaluationChange {
    /// ID of the event.
    pub event_id: String,
    /// ID of the session.
    pub session_id: String,
    /// ID of the turn.
    pub turn_id: String,
    /// The evaluation.
    pub evaluation: OutcomeEvaluation,
    /// Random alphanumeric padding. Present when stream obfuscation is enabled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub obfuscation: Option<String>,
}

/// The session reported an error.
#[derive(Debug, Clone, Ser, De)]
pub struct SessionErrorEvent {
    /// The unique ID of the event.
    pub event_id: String,
    /// The ID of the session associated with the event.
    pub session_id: String,
    /// The error that occurred.
    pub error: SessionError,
    /// Random alphanumeric padding. Present when stream obfuscation is enabled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub obfuscation: Option<String>,
}

/// Spending crossed a share of the budget.
#[derive(Debug, Clone, Ser, De)]
pub struct BudgetConsumed {
    /// The unique event ID. Retries of this crossing retain the same ID.
    pub event_id: String,
    /// The session whose spending crossed the threshold.
    pub session_id: String,
    /// The highest newly crossed integer percentage. Additional values may be enabled.
    pub threshold_percentage: u64,
    /// The limit used for this crossing, unaffected by later budget edits.
    pub spend_control: BudgetLimit,
    /// Random alphanumeric padding. Present when stream obfuscation is enabled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub obfuscation: Option<String>,
}

/// The state of a session environment changed.
#[derive(Debug, Clone, Ser, De)]
pub struct EnvironmentChange {
    /// The unique ID of the event.
    pub event_id: String,
    /// The ID of the session associated with the event.
    pub session_id: String,
    /// The ID of the turn associated with the event, when applicable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turn_id: Option<String>,
    /// The current environment state.
    pub environment: Box<EnvironmentState>,
    /// Random alphanumeric padding. Present when stream obfuscation is enabled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub obfuscation: Option<String>,
}

/// A session environment was reset.
#[derive(Debug, Clone, Ser, De)]
pub struct EnvironmentReset {
    /// The unique ID of the event.
    pub event_id: String,
    /// The ID of the session associated with the event.
    pub session_id: String,
    /// The associated turn, when applicable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turn_id: Option<String>,
    /// The stable environment ID, retained across sandbox replacements.
    pub environment_id: String,
    /// Monotonically increasing reset number. Repeated notifications share this number.
    pub reset_count: u64,
    /// Random alphanumeric padding. Present when stream obfuscation is enabled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub obfuscation: Option<String>,
}

/// More output from a running command.
#[derive(Debug, Clone, Ser, De)]
pub struct CommandOutputDelta {
    /// The unique ID of the event.
    pub event_id: String,
    /// The ID of the session associated with the event.
    pub session_id: String,
    /// The ID of the turn associated with the event, when applicable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turn_id: Option<String>,
    /// The ID of the command execution item.
    pub item_id: String,
    /// The index of the item in the turn output.
    pub output_index: u64,
    /// The output text that was appended.
    pub delta: String,
    /// Random alphanumeric padding. Present when stream obfuscation is enabled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub obfuscation: Option<String>,
}

/// The session changed state.
#[derive(Debug, Clone, Ser, De)]
pub struct SessionChange {
    /// The unique ID of the event.
    pub event_id: String,
    /// The session that was created.
    pub session: Box<AgentSession>,
    /// Random alphanumeric padding. Present when stream obfuscation is enabled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub obfuscation: Option<String>,
}

/// A turn changed state.
#[derive(Debug, Clone, Ser, De)]
pub struct TurnChange {
    /// The unique ID of the event.
    pub event_id: String,
    /// The ID of the session associated with the event.
    pub session_id: String,
    /// The ID of the turn associated with the event.
    pub turn_id: String,
    /// The turn at the time it was created.
    pub turn: Turn,
    /// Random alphanumeric padding. Present when stream obfuscation is enabled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub obfuscation: Option<String>,
    /// Token usage by the root agent during the turn, when available.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage: Option<TokenUsage>,
}

/// An item was added or finished.
#[derive(Debug, Clone, Ser, De)]
pub struct ItemChange {
    /// The unique ID of the event.
    pub event_id: String,
    /// The ID of the session associated with the event.
    pub session_id: String,
    /// The ID of the turn associated with the event, when applicable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turn_id: Option<String>,
    /// The index of the item in the turn output, when the item is agent output.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output_index: Option<u64>,
    /// The item that was added.
    pub item: Box<SessionItem>,
    /// Random alphanumeric padding. Present when stream obfuscation is enabled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub obfuscation: Option<String>,
}

/// A subagent was created, became active or closed.
#[derive(Debug, Clone, Ser, De)]
pub struct SubagentChange {
    /// The unique ID of the event.
    pub event_id: String,
    /// The subagent that was created.
    pub subagent: Subagent,
    /// Random alphanumeric padding. Present when stream obfuscation is enabled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub obfuscation: Option<String>,
}

/// A content part was added or finished.
#[derive(Debug, Clone, Ser, De)]
pub struct ContentPartChange {
    /// The unique ID of the event.
    pub event_id: String,
    /// The ID of the session associated with the event.
    pub session_id: String,
    /// The ID of the turn associated with the event, when applicable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turn_id: Option<String>,
    /// The ID of the message item.
    pub item_id: String,
    /// The index of the item in the turn output.
    pub output_index: u64,
    /// The index of the content part in the message.
    pub content_index: u64,
    /// The initial content part.
    pub part: ContentPart,
    /// Random alphanumeric padding. Present when stream obfuscation is enabled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub obfuscation: Option<String>,
}

/// More text of an output or a reasoning summary. `content_index` is set for output,
/// `summary_index` for a summary.
#[derive(Debug, Clone, Ser, De)]
pub struct TextDelta {
    /// The unique ID of the event.
    pub event_id: String,
    /// The ID of the session associated with the event.
    pub session_id: String,
    /// The ID of the turn associated with the event, when applicable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turn_id: Option<String>,
    /// The ID of the message item.
    pub item_id: String,
    /// The index of the item in the turn output.
    pub output_index: u64,
    /// The index of the content part in the message.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content_index: Option<u64>,
    /// The text that was appended.
    pub delta: String,
    /// Random alphanumeric padding. Present when stream obfuscation is enabled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub obfuscation: Option<String>,
    /// The index of the summary content part.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary_index: Option<u64>,
}

/// The full text of an output or a reasoning summary. `content_index` is set for output,
/// `summary_index` for a summary.
#[derive(Debug, Clone, Ser, De)]
pub struct TextDone {
    /// The unique ID of the event.
    pub event_id: String,
    /// The ID of the session associated with the event.
    pub session_id: String,
    /// The ID of the turn associated with the event, when applicable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turn_id: Option<String>,
    /// The ID of the message item.
    pub item_id: String,
    /// The index of the item in the turn output.
    pub output_index: u64,
    /// The index of the content part in the message.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content_index: Option<u64>,
    /// The complete output text.
    pub text: String,
    /// Random alphanumeric padding. Present when stream obfuscation is enabled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub obfuscation: Option<String>,
    /// The index of the summary content part.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary_index: Option<u64>,
}

/// A reasoning summary part was added or finished.
#[derive(Debug, Clone, Ser, De)]
pub struct SummaryPartChange {
    /// The unique ID of the event.
    pub event_id: String,
    /// The ID of the session associated with the event.
    pub session_id: String,
    /// The ID of the turn associated with the event, when applicable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turn_id: Option<String>,
    /// The ID of the reasoning item.
    pub item_id: String,
    /// The index of the item in the turn output.
    pub output_index: u64,
    /// The index of the summary content part.
    pub summary_index: u64,
    /// The initial summary part.
    pub part: ContentPart,
    /// Random alphanumeric padding. Present when stream obfuscation is enabled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub obfuscation: Option<String>,
    /// Present as `incomplete` when summary generation was interrupted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
}

/// The current state of a session environment.
#[derive(Debug, Clone, Ser, De)]
pub struct EnvironmentState {
    /// The public ID of the environment.
    pub id: String,
    /// The environment type.
    #[serde(rename = "type")]
    pub type_field: String,
    /// The environment's connection status.
    pub status: EnvironmentStatus,
    /// The error reported while preparing the environment, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<EnvironmentError>,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

/// An error reported while preparing a session environment.
#[derive(Debug, Clone, Ser, De)]
pub struct EnvironmentError {
    /// The error type.
    #[serde(rename = "type")]
    pub type_field: String,
    /// A machine-readable error code.
    pub code: String,
    /// A human-readable error message.
    pub message: String,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

/// An error payload with the same public fields as Responses API streaming errors.
#[derive(Debug, Clone, Ser, De)]
pub struct SessionError {
    /// The error type.
    #[serde(rename = "type")]
    pub type_field: String,
    /// The machine-readable error code, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    /// A customer-safe explanation of the error.
    pub message: String,
    /// The request parameter associated with the error, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub param: Option<String>,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

/// The spending limit captured when a percentage threshold was crossed.
#[derive(Debug, Clone, Ser, De)]
pub struct BudgetLimit {
    /// The currency of the limit, always USD.
    pub currency: String,
    /// The positive limit in USD cents at the time of this event.
    pub limit: u64,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}
