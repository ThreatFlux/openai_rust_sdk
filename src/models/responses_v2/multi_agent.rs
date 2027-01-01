//! Server-hosted subagents, a beta of the Responses API

use super::{ContentPart, ResponseItem};
use crate::models::shapes::string_enum;
use crate::models::wire::reply;
use crate::{De, Ser};
use serde_json::Value;

/// Turns on subagents that the API runs for a response.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Ser, De)]
#[non_exhaustive]
pub struct MultiAgentConfig {
    /// Whether the model may use subagents
    pub enabled: bool,
    /// How many subagents may be active at once in the whole tree, without the
    /// root agent. Defaults to 3.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_concurrent_subagents: Option<u32>,
}

impl MultiAgentConfig {
    /// Turn subagents on
    #[must_use]
    pub const fn enabled() -> Self {
        Self {
            enabled: true,
            max_concurrent_subagents: None,
        }
    }

    /// Limit how many subagents may be active at once
    #[must_use]
    pub const fn with_max_concurrent_subagents(mut self, limit: u32) -> Self {
        self.max_concurrent_subagents = Some(limit);
        self
    }
}

string_enum! {
    /// What an agent asked the multi-agent runtime to do.
    pub enum MultiAgentAction {
        /// Start a subagent
        SpawnAgent = "spawn_agent",
        /// Stop a subagent's current work
        InterruptAgent = "interrupt_agent",
        /// List the agents
        ListAgents = "list_agents",
        /// Send a message to an agent
        SendMessage = "send_message",
        /// Give an agent another task
        FollowupTask = "followup_task",
        /// Wait for an agent
        WaitAgent = "wait_agent",
    }
}

reply! {
    /// A message that one agent sent to another.
    AgentMessage {
        /// Item ID
        #[serde(default, skip_serializing_if = "Option::is_none")]
        id: Option<String>,
        /// Sending agent
        author: String,
        /// Receiving agent
        recipient: String,
        /// Text, images or encrypted content
        #[serde(default)]
        content: Vec<ContentPart>,
    }
}

reply! {
    /// An action that an agent asked for. The API runs it.
    MultiAgentCall {
        /// Item ID
        #[serde(default, skip_serializing_if = "Option::is_none")]
        id: Option<String>,
        /// Links the call to its output
        call_id: String,
        /// Requested action
        action: MultiAgentAction,
        /// Arguments as a JSON string
        arguments: String,
    }
}

reply! {
    /// The result of a [`MultiAgentCall`].
    MultiAgentCallOutput {
        /// Item ID
        #[serde(default, skip_serializing_if = "Option::is_none")]
        id: Option<String>,
        /// Links the output to its call
        call_id: String,
        /// Action that gave this result
        action: MultiAgentAction,
        /// Text that the action returned
        output: Vec<ContentPart>,
    }
}

/// An item that only multi-agent responses hold.
#[derive(Debug, Clone, PartialEq, Ser, De)]
#[serde(tag = "type", rename_all = "snake_case")]
#[non_exhaustive]
pub enum MultiAgentItem {
    /// A message between agents
    AgentMessage(AgentMessage),
    /// A requested action
    MultiAgentCall(MultiAgentCall),
    /// The result of an action
    MultiAgentCallOutput(MultiAgentCallOutput),
}

impl ResponseItem {
    /// Read the item as one that only multi-agent responses hold.
    ///
    /// Returns `None` for every other item.
    #[must_use]
    pub fn multi_agent_item(&self) -> Option<MultiAgentItem> {
        serde_json::to_value(self)
            .and_then(serde_json::from_value)
            .ok()
    }

    /// Name of the agent that produced the item in a multi-agent response
    #[must_use]
    pub fn agent_name(&self) -> Option<&str> {
        agent_name(self.extra.get("agent"))
    }
}

/// Read the name out of an `agent` tag
pub(super) fn agent_name(agent: Option<&Value>) -> Option<&str> {
    agent?.get("agent_name")?.as_str()
}
