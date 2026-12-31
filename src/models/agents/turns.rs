//! Turns, subagents, artifacts, outcome evaluations and traces of a session

use super::input::ContentPart;
use super::sessions::{PromptCacheOptions, TokenUsage};
use crate::models::shapes::{Unmodeled, string_enum};
use crate::{De, Ser};
use serde_json::{Map, Value};

string_enum! {
    /// The current status of a turn.
    pub enum TurnStatus {
        /// `queued`.
        Queued = "queued",
        /// `in_progress`.
        InProgress = "in_progress",
        /// `waiting`.
        Waiting = "waiting",
        /// `completed`.
        Completed = "completed",
        /// `failed`.
        Failed = "failed",
        /// `cancelled`.
        Cancelled = "cancelled",
    }
}

string_enum! {
    /// The current status of a subagent.
    pub enum SubagentStatus {
        /// `active`.
        Active = "active",
        /// `closed`.
        Closed = "closed",
    }
}

string_enum! {
    /// State of an outcome evaluation.
    pub enum EvaluationStatus {
        /// `queued`.
        Queued = "queued",
        /// `in_progress`.
        InProgress = "in_progress",
        /// `completed`.
        Completed = "completed",
        /// `interrupted`.
        Interrupted = "interrupted",
        /// `failed`.
        Failed = "failed",
    }
}

string_enum! {
    /// Result of an outcome evaluation.
    pub enum Verdict {
        /// `pass`.
        Pass = "pass",
        /// `needs_revision`.
        NeedsRevision = "needs_revision",
    }
}

/// Why a turn, evaluation or automation run failed.
#[derive(Debug, Clone, Ser, De)]
pub struct ErrorDetail {
    /// A stable, machine-readable failure category.
    pub code: String,
    /// A customer-safe explanation of the failure.
    pub message: String,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

/// The canonical public representation of a session turn.
#[derive(Debug, Clone, Ser, De)]
pub struct Turn {
    /// Prompt cache lifetime selected when this turn started, including an inherited session
    /// TTL. Null when the turn used the model default or no TTL was recorded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt_cache_options: Option<PromptCacheOptions>,
    /// The ID of the turn.
    pub id: String,
    /// The object type. Always `agent.session.turn`.
    pub object: String,
    /// The ID of the session that owns the turn.
    pub session_id: String,
    /// The ID of the agent that ran the turn.
    pub agent_id: String,
    /// The ID of the subagent that ran the turn, if applicable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subagent_id: Option<String>,
    /// The current status of the turn.
    pub status: TurnStatus,
    /// The Unix timestamp, in seconds, used to order the turn by creation time. Subagent turns
    /// use their start time, falling back to completion time or the subagent opening time when
    /// the preceding timestamps are unavailable.
    pub created_at: u64,
    /// The Unix timestamp, in seconds, when the turn started.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub started_at: Option<u64>,
    /// The Unix timestamp, in seconds, when the turn reached a terminal state.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub completed_at: Option<u64>,
    /// A customer-safe error. Non-null only for a failed turn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<ErrorDetail>,
    /// Best-effort token usage for the turn, or null if unknown. A root turn includes usage
    /// from subagent turns attributed to it. A subagent turn reports its own usage. Recorded
    /// usage may change.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage: Option<TokenUsage>,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

/// A subagent created within a session.
#[derive(Debug, Clone, Ser, De)]
pub struct Subagent {
    /// Best-effort token usage across this subagent's own turns, including turns after a
    /// resume. On list and retrieve, null means a subtotal is unavailable. Nested subagents
    /// have their own subtotals.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage: Option<TokenUsage>,
    /// The ID of the subagent.
    pub id: String,
    /// The object type. Always `agent.session.subagent`.
    pub object: String,
    /// The ID of the session that owns the subagent.
    pub session_id: String,
    /// The runner-assigned nickname, or null when unavailable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Initial task content, or null when unavailable. Text may contain placeholders for images
    /// or audio when only a preview is available.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instructions: Option<Vec<ContentPart>>,
    /// The ID of the agent that created this subagent.
    pub parent_agent_id: String,
    /// The current status of the subagent.
    pub status: SubagentStatus,
    /// The Unix timestamp, in seconds, when the subagent was first opened. Resuming does not
    /// change it.
    pub opened_at: u64,
    /// The Unix timestamp, in seconds, when the subagent was closed. Null while active,
    /// including after resume.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub closed_at: Option<u64>,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

/// An immutable file published by a completed hosted session turn.
#[derive(Debug, Clone, Ser, De)]
pub struct SessionArtifact {
    /// The immutable artifact ID.
    pub id: String,
    /// The object type. Always `agent.session.artifact`.
    pub object: String,
    /// The ID of the session that owns the artifact.
    pub session_id: String,
    /// The ID of the environment that produced the artifact.
    pub environment_id: String,
    /// The ID of the completed turn that published the artifact.
    pub turn_id: String,
    /// The original absolute file path in the execution environment.
    pub path: String,
    /// The immutable artifact size in bytes.
    pub size_bytes: u64,
    /// The Unix timestamp, in seconds, when the artifact was published.
    pub created_at: u64,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

/// One check of a turn against the session's outcome.
#[derive(Debug, Clone, Ser, De)]
pub struct OutcomeEvaluation {
    /// ID of the resource.
    pub id: String,
    /// ID of the session.
    pub session_id: String,
    /// ID of the outcome.
    pub outcome_id: String,
    /// ID of the turn.
    pub turn_id: String,
    /// Which evaluation round this is.
    pub iteration: u64,
    /// State of the evaluation.
    pub status: EvaluationStatus,
    /// Tokens used by this evaluation alone, or null when unavailable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage: Option<TokenUsage>,
    /// Result, once the evaluation has completed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verdict: Option<Verdict>,
    /// What the evaluator said about the turn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feedback: Option<String>,
    /// Why the evaluation failed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<ErrorDetail>,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

/// A trace of one turn, in OpenTelemetry form.
#[derive(Debug, Clone, Ser, De)]
pub struct SessionTrace {
    /// The root turn ID. Use this ID as the pagination anchor.
    pub id: String,
    /// The object type, which is always `agent.session.trace`.
    pub object: String,
    /// The session that owns this trace.
    pub session_id: String,
    /// The Unix timestamp in seconds when the root turn was created.
    pub created_at: u64,
    /// An OTLP JSON ExportTraceServiceRequest containing resourceSpans. Only currently
    /// published data is returned; later trace updates are not awaited.
    pub otlp: Value,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}
