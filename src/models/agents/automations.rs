//! Automations: agent runs on a schedule or at a set time

use super::agent::{SessionAgent, SessionAgentConfig};
use super::environments::{Environment, EnvironmentConfig};
use super::input::InputMessage;
use super::turns::ErrorDetail;
use crate::models::shapes::{Unmodeled, setters, string_enum};
use crate::{De, Ser};
use serde_json::{Map, Value};
use std::collections::HashMap;

string_enum! {
    /// State of an automation.
    pub enum AutomationStatus {
        /// `active`.
        Active = "active",
        /// `paused`.
        Paused = "paused",
        /// `completed`.
        Completed = "completed",
    }
}

string_enum! {
    /// State of an automation run.
    pub enum InvocationStatus {
        /// `queued`.
        Queued = "queued",
        /// `completed`.
        Completed = "completed",
        /// `failed`.
        Failed = "failed",
        /// `skipped`.
        Skipped = "skipped",
    }
}

/// The session an automation invocation targets.
#[derive(Debug, Clone, Ser, De)]
#[serde(tag = "type")]
#[non_exhaustive]
pub enum AutomationTargetConfig {
    /// Create a session for each invocation.
    #[serde(rename = "new_session")]
    NewSession(Box<NewSessionTargetConfig>),
    /// Deliver instructions to an existing session.
    #[serde(rename = "existing_session")]
    ExistingSession {
        /// The session receiving each invocation.
        session_id: String,
        /// Instructions delivered as an automation notification.
        instructions: String,
    },
    /// A variant this SDK doesn't model, as received.
    #[serde(untagged)]
    Other(Unmodeled<Value>),
}

/// Create a session for each invocation.
#[derive(Debug, Clone, Ser, De)]
#[non_exhaustive]
pub struct NewSessionTargetConfig {
    /// Inline agent configuration. Provide exactly one of agent and agent_id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<SessionAgentConfig>,
    /// A saved agent ID. Provide exactly one of agent and agent_id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent_id: Option<String>,
    /// The execution environment for each new session.
    pub environment: EnvironmentConfig,
    /// Initial user messages submitted with each new session.
    #[serde(default)]
    pub input: Vec<InputMessage>,
    /// The IDs of vaults made available to each new session.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vault_ids: Option<Vec<String>>,
    /// Metadata attached to each new session.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metadata: Option<HashMap<String, String>>,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

impl NewSessionTargetConfig {
    /// Create it from the required fields.
    #[must_use]
    pub fn new(environment: EnvironmentConfig, input: Vec<InputMessage>) -> Self {
        Self {
            agent: None,
            agent_id: None,
            environment,
            input,
            vault_ids: None,
            metadata: None,
            extra: Unmodeled::default(),
        }
    }

    /// Forget the agent, before another one is set in either way
    fn leave_agent(&mut self) {
        self.agent = None;
        self.agent_id = None;
    }
}

setters! {
    NewSessionTargetConfig {
        with_agent(agent: SessionAgentConfig) [after leave_agent];
        with_agent_id(agent_id: into String) [after leave_agent];
        with_vault_ids(vault_ids: Vec<String>);
        with_metadata(metadata: HashMap<String, String>);
    }
}

/// Saved target configuration, excluding confidential request-only values.
#[derive(Debug, Clone, Ser, De)]
#[serde(tag = "type")]
#[non_exhaustive]
pub enum AutomationTarget {
    /// Each run starts a new session.
    #[serde(rename = "new_session")]
    NewSession(Box<NewSessionTarget>),
    /// Each run sends instructions to an existing session.
    #[serde(rename = "existing_session")]
    ExistingSession {
        /// The session receiving each invocation.
        session_id: String,
        /// Saved instructions delivered as an automation notification.
        instructions: String,
    },
    /// A variant this SDK doesn't model, as received.
    #[serde(untagged)]
    Other(Unmodeled<Value>),
}

/// The session that each run starts.
#[derive(Debug, Clone, Ser, De)]
pub struct NewSessionTarget {
    /// The saved agent reference, or null when an inline agent is configured.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent_id: Option<String>,
    /// The inline agent configuration, or null when agent_id is configured.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<SessionAgent>,
    /// Configuration or references used to select the execution environment.
    pub environment: Environment,
    /// Initial input delivered to each new session.
    #[serde(default)]
    pub input: Vec<InputMessage>,
    /// Vaults made available to each new session.
    #[serde(default)]
    pub vault_ids: Vec<String>,
    /// Metadata attached to each new session.
    #[serde(default)]
    pub metadata: HashMap<String, String>,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

/// How the automation was created, independently of how an invocation started.
#[derive(Debug, Clone, Ser, De)]
#[serde(tag = "type")]
#[non_exhaustive]
pub enum AutomationCreator {
    /// Created through the API.
    #[serde(rename = "developer")]
    Developer,
    /// Created by an agent during a session.
    #[serde(rename = "agent")]
    Agent {
        /// The creator session, which is also the automation's target.
        session_id: String,
        /// The tool call that created the automation.
        tool_call_id: String,
    },
    /// A variant this SDK doesn't model, as received.
    #[serde(untagged)]
    Other(Unmodeled<Value>),
}

/// An automation. A `periodic` one has `expression` and `timezone`, a `once` one has `run_at`.
#[derive(Debug, Clone, Ser, De)]
pub struct Automation {
    /// The type of the object. Always `periodic`.
    #[serde(rename = "type")]
    pub type_field: String,
    /// The automation ID.
    pub id: String,
    /// Always `agent.automation`.
    pub object: String,
    /// The creation time as a Unix timestamp in seconds.
    pub created_at: u64,
    /// The automation's display name.
    pub name: String,
    /// The session configuration or existing session receiving invocations.
    pub target: AutomationTarget,
    /// Custom string key-value pairs attached to the automation.
    #[serde(default)]
    pub metadata: HashMap<String, String>,
    /// Service-recorded provenance; callers cannot supply this field.
    pub created_by: AutomationCreator,
    /// Why the service paused this schedule, or null for other schedules.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pause_reason: Option<String>,
    /// The cron expression determining scheduled occurrences.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expression: Option<String>,
    /// The timezone used to interpret the expression.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timezone: Option<String>,
    /// Whether scheduled delivery is active or paused.
    pub status: AutomationStatus,
    /// The Unix timestamp, in seconds, of the scheduled occurrence.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run_at: Option<u64>,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

/// Updates configuration; timing fields must match the stored automation type.
#[derive(Debug, Clone, Default, Ser, De)]
#[non_exhaustive]
pub struct UpdateAutomationRequest {
    /// New name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Replaces the complete target, retaining its type and any creator session.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<AutomationTargetConfig>,
    /// Replaces all metadata; omit to leave unchanged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metadata: Option<HashMap<String, String>>,
    /// Only accepted for periodic automations.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expression: Option<String>,
    /// Only accepted for periodic automations.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timezone: Option<String>,
    /// A future Unix timestamp in seconds; accepted only before a one-time scheduled invocation
    /// exists.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run_at: Option<u64>,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

impl UpdateAutomationRequest {
    /// Start empty; every field is optional.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

setters! {
    UpdateAutomationRequest {
        with_name(name: into String);
        with_target(target: AutomationTargetConfig);
        with_metadata(metadata: HashMap<String, String>);
        with_expression(expression: into String);
        with_timezone(timezone: into String);
        with_run_at(run_at: u64);
    }
}

/// What started an automation run.
#[derive(Debug, Clone, Ser, De)]
#[serde(tag = "type")]
#[non_exhaustive]
pub enum InvocationSource {
    /// Started by a request.
    #[serde(rename = "manual")]
    Manual,
    /// Started by the schedule.
    #[serde(rename = "automation")]
    Automation {
        /// The automation snapshot for this occurrence, excluding confidential values.
        automation: Box<Automation>,
    },
    /// A variant this SDK doesn't model, as received.
    #[serde(untagged)]
    Other(Unmodeled<Value>),
}

/// One attempted delivery by an automation.
#[derive(Debug, Clone, Ser, De)]
pub struct AutomationInvocation {
    /// The invocation ID.
    pub id: String,
    /// Always `agent.automation.invocation`.
    pub object: String,
    /// The automation that owns the invocation.
    pub automation_id: String,
    /// The creation time as a Unix timestamp in seconds.
    pub created_at: u64,
    /// Whether the invocation was manual or scheduled.
    pub source: InvocationSource,
    /// The intended occurrence as a Unix timestamp in seconds, or null for manual runs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scheduled_at: Option<u64>,
    /// The target or newly created session ID, or null before one is available.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
    /// Delivery status; completed does not mean the agent's work has finished.
    pub status: InvocationStatus,
    /// Why an occurrence was skipped, or null when it was not skipped.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skip_reason: Option<String>,
    /// The permanent delivery failure, or null when no failure occurred.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<ErrorDetail>,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

/// When an automation runs
#[derive(Debug, Clone, Ser, De)]
#[serde(tag = "type", rename_all = "snake_case")]
#[non_exhaustive]
pub enum AutomationSchedule {
    /// Runs again and again
    Periodic {
        /// Cron expression
        expression: String,
        /// IANA time zone of the expression
        timezone: String,
    },
    /// Runs once
    Once {
        /// Unix timestamp of the run
        run_at: u64,
    },
}

/// Creates an automation
#[derive(Debug, Clone, Ser, De)]
#[non_exhaustive]
pub struct CreateAutomationRequest {
    /// Name of the automation
    pub name: String,
    /// What each run does
    pub target: AutomationTargetConfig,
    /// When it runs
    #[serde(flatten)]
    pub schedule: AutomationSchedule,
    /// Key-value pairs attached to the automation
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metadata: Option<HashMap<String, String>>,
}

impl CreateAutomationRequest {
    /// Create it from the required fields
    #[must_use]
    pub fn new(
        name: impl Into<String>,
        target: AutomationTargetConfig,
        schedule: AutomationSchedule,
    ) -> Self {
        Self {
            name: name.into(),
            target,
            schedule,
            metadata: None,
        }
    }
}

setters! {
    CreateAutomationRequest {
        with_metadata(metadata: HashMap<String, String>);
    }
}
