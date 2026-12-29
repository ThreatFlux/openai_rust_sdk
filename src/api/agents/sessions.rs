//! Sessions, their events, turns, items, subagents, artifacts, outcomes and traces

use super::{AgentEventStream, AgentsApi, idempotency_key, stream};
use crate::api::common::{StandardListParams, build_list_query_params};
use crate::api::rest::{Rest, endpoints, metadata_query};
use crate::error::{OpenAIError, Result};
use crate::models::agents::{
    AgentSession, CreateAgentSessionRequest, OutcomeEvaluation, SessionArtifact, SessionInputEvent,
    SessionItem, SessionTrace, Subagent, Turn, UpdateAgentSessionRequest,
};
use crate::models::shapes::{Deleted, Page};
use reqwest::Method;
use serde::de::IgnoredAny;
use serde_json::json;
use std::collections::HashMap;

/// Settings for listing sessions
#[derive(Debug, Clone, Default)]
#[non_exhaustive]
pub struct ListAgentSessionsParams {
    /// Pagination and order
    pub page: StandardListParams,
    /// Only sessions whose root agent has this ID
    pub agent_id: Option<String>,
    /// Only sessions with all of these metadata pairs
    pub metadata: HashMap<String, String>,
}

impl ListAgentSessionsParams {
    /// List all sessions with these pagination settings
    #[must_use]
    pub fn new(page: StandardListParams) -> Self {
        Self {
            page,
            ..Self::default()
        }
    }

    /// Only list sessions of this root agent
    #[must_use]
    pub fn with_agent_id(mut self, agent_id: impl Into<String>) -> Self {
        self.agent_id = Some(agent_id.into());
        self
    }

    /// Only list sessions with this metadata pair. Pairs add up.
    #[must_use]
    pub fn with_metadata(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.metadata.insert(key.into(), value.into());
        self
    }
}

impl AgentsApi {
    /// List sessions
    pub async fn list_sessions(
        &self,
        params: &ListAgentSessionsParams,
    ) -> Result<Page<AgentSession>> {
        let mut query = build_list_query_params(&params.page);
        if let Some(agent_id) = &params.agent_id {
            query.push(("agent_id".to_string(), agent_id.clone()));
        }
        metadata_query(&mut query, &params.metadata);
        self.rest.get(&["agents", "sessions"], query).await
    }

    /// Create a session, with its first input if the request has one.
    ///
    /// Fails if the request asks for a stream; use [`Self::create_session_stream`] for that.
    /// The request is sent once, whatever the client's retry policy is, because a retry
    /// after a timeout could create a second session.
    pub async fn create_session(
        &self,
        request: &CreateAgentSessionRequest,
    ) -> Result<AgentSession> {
        if request.stream == Some(true) {
            return Err(OpenAIError::invalid_request(
                "Use create_session_stream for a request with stream set",
            ));
        }
        let call = self
            .rest
            .request(Method::POST, &["agents", "sessions"])?
            .json(request)?;
        Ok(call.without_retries().send().await?.data)
    }

    /// Create a session and stream its events. Like [`Self::create_session`], it's sent once.
    pub async fn create_session_stream(
        &self,
        request: &CreateAgentSessionRequest,
    ) -> Result<AgentEventStream> {
        let call = self
            .rest
            .request(Method::POST, &["agents", "sessions"])?
            .json(&request.clone().with_stream(true))?;
        Ok(stream::decode(Rest::stream(call.without_retries()).await?))
    }

    /// Stream the live events of a session.
    ///
    /// The API pads events against traffic analysis; `include_obfuscation: Some(false)`
    /// turns that off for this connection.
    pub async fn stream_session_events(
        &self,
        session_id: &str,
        include_obfuscation: Option<bool>,
    ) -> Result<AgentEventStream> {
        let call = self
            .rest
            .request(Method::GET, &["agents", "sessions", session_id, "events"])?
            .query(
                include_obfuscation.map(|on| ("include_obfuscation".to_string(), on.to_string())),
            );
        Ok(stream::decode(Rest::stream(call).await?))
    }

    /// Send input to a session: messages, tool results, approvals or a cancellation.
    ///
    /// Success means that the input was accepted, not that it was processed. Repeating
    /// a message with the same idempotency key within 24 hours doesn't send it twice.
    /// Without a key the client's retry policy doesn't apply.
    pub async fn send_session_events(
        &self,
        session_id: &str,
        events: &[SessionInputEvent],
        idempotency: Option<&str>,
    ) -> Result<()> {
        let call = self
            .rest
            .request(Method::POST, &["agents", "sessions", session_id, "events"])?
            .json(&json!({ "events": events }))?;
        idempotency_key(call, idempotency)?
            .send::<IgnoredAny>()
            .await?;
        Ok(())
    }

    /// List the files a session produced, optionally only those of one environment
    pub async fn list_session_artifacts(
        &self,
        session_id: &str,
        environment_id: Option<&str>,
        params: &StandardListParams,
    ) -> Result<Page<SessionArtifact>> {
        let mut query = build_list_query_params(params);
        if let Some(environment_id) = environment_id {
            query.push(("environment_id".to_string(), environment_id.to_string()));
        }
        self.rest
            .get(&["agents", "sessions", session_id, "artifacts"], query)
            .await
    }

    /// Download the content of an artifact
    pub async fn retrieve_session_artifact_content(
        &self,
        session_id: &str,
        artifact_id: &str,
    ) -> Result<bytes::Bytes> {
        let segments = [
            "agents",
            "sessions",
            session_id,
            "artifacts",
            artifact_id,
            "content",
        ];
        let response = self
            .rest
            .request(Method::GET, &segments)?
            .send_raw()
            .await?;
        Ok(response.bytes().await?)
    }
}

endpoints! { AgentsApi {
    /// Retrieve a session
    get retrieve_session(session_id) -> AgentSession = ["agents", "sessions", session_id];
    /// Update a session. Fields that aren't set stay as they are.
    post update_session(session_id; UpdateAgentSessionRequest) -> AgentSession =
        ["agents", "sessions", session_id];
    /// Delete a session
    delete delete_session(session_id) -> Deleted = ["agents", "sessions", session_id];
    /// Retrieve the details of an artifact
    get retrieve_session_artifact(session_id, artifact_id) -> SessionArtifact =
        ["agents", "sessions", session_id, "artifacts", artifact_id];
    /// Delete an artifact
    delete delete_session_artifact(session_id, artifact_id) -> Deleted =
        ["agents", "sessions", session_id, "artifacts", artifact_id];
    /// List the items of a session
    list list_session_items(session_id) -> Page<SessionItem> =
        ["agents", "sessions", session_id, "items"];
    /// List the turns of a session
    list list_session_turns(session_id) -> Page<Turn> =
        ["agents", "sessions", session_id, "turns"];
    /// Retrieve a turn
    get retrieve_session_turn(session_id, turn_id) -> Turn =
        ["agents", "sessions", session_id, "turns", turn_id];
    /// List the items of a turn
    list list_session_turn_items(session_id, turn_id) -> Page<SessionItem> =
        ["agents", "sessions", session_id, "turns", turn_id, "items"];
    /// List the traces of a session
    list list_session_traces(session_id) -> Page<SessionTrace> =
        ["agents", "sessions", session_id, "traces"];
    /// List the evaluations of an outcome
    list list_outcome_evaluations(session_id, outcome_id) -> Page<OutcomeEvaluation> =
        ["agents", "sessions", session_id, "outcomes", outcome_id, "evaluations"];
    /// Retrieve one evaluation of an outcome
    get retrieve_outcome_evaluation(session_id, outcome_id, evaluation_id) -> OutcomeEvaluation =
        ["agents", "sessions", session_id, "outcomes", outcome_id, "evaluations", evaluation_id];
    /// List the subagents of a session
    list list_subagents(session_id) -> Page<Subagent> =
        ["agents", "sessions", session_id, "subagents"];
    /// Retrieve a subagent
    get retrieve_subagent(session_id, subagent_id) -> Subagent =
        ["agents", "sessions", session_id, "subagents", subagent_id];
    /// List the items of a subagent
    list list_subagent_items(session_id, subagent_id) -> Page<SessionItem> =
        ["agents", "sessions", session_id, "subagents", subagent_id, "items"];
    /// List the turns of a subagent
    list list_subagent_turns(session_id, subagent_id) -> Page<Turn> =
        ["agents", "sessions", session_id, "subagents", subagent_id, "turns"];
    /// Retrieve a turn of a subagent
    get retrieve_subagent_turn(session_id, subagent_id, turn_id) -> Turn =
        ["agents", "sessions", session_id, "subagents", subagent_id, "turns", turn_id];
    /// List the items of a subagent's turn
    list list_subagent_turn_items(session_id, subagent_id, turn_id) -> Page<SessionItem> =
        ["agents", "sessions", session_id, "subagents", subagent_id, "turns", turn_id, "items"];
} }
