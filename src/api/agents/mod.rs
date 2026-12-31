//! # Agents API (public beta)
//!
//! Client for reusable agents and the sessions, environments, automations and
//! stores around them. Every request carries `OpenAI-Beta: agents=v1`.
//! Credentials for agent sessions live in [`VaultsApi`](crate::api::vaults::VaultsApi).
//!
//! ```rust,no_run
//! use futures::StreamExt;
//! use openai_rust_sdk::api::agents::AgentsApi;
//! use openai_rust_sdk::api::common::ApiClientConstructors;
//! use openai_rust_sdk::models::agents::{
//!     AgentSessionEvent, CreateAgentRequest, CreateAgentSessionRequest,
//! };
//!
//! # async fn run() -> openai_rust_sdk::Result<()> {
//! let agents = AgentsApi::new("your-api-key")?;
//! let agent = agents
//!     .create_agent(&CreateAgentRequest::new("gpt-6.2-sol").with_instructions("Be brief."))
//!     .await?;
//! let request = CreateAgentSessionRequest::new()
//!     .with_agent_id(agent.id)
//!     .with_input("What is a vault?");
//! let mut events = agents.create_session_stream(&request).await?;
//! while let Some(event) = events.next().await {
//!     match event?.event {
//!         AgentSessionEvent::TurnOutputTextDelta(delta) => print!("{}", delta.delta),
//!         AgentSessionEvent::TurnCompleted(_) => println!("\n[done]"),
//!         AgentSessionEvent::TurnFailed(_)
//!         | AgentSessionEvent::TurnCancelled(_)
//!         | AgentSessionEvent::BudgetReached(_)
//!         | AgentSessionEvent::Failed(_)
//!         | AgentSessionEvent::Error(_) => println!("\nThe answer isn't complete."),
//!         _ => {}
//!     }
//! }
//! # Ok(())
//! # }
//! ```

mod automations;
mod environments;
mod sessions;
mod stores;
mod stream;

pub use environments::ListEnvironmentFilesParams;
pub use sessions::ListAgentSessionsParams;
pub use stream::{AgentEventEnvelope, AgentEventStream};

use crate::api::base::{ApiRequest, HttpClient};
use crate::api::common::ApiClientConstructors;
use crate::api::rest::{Rest, endpoints};
use crate::error::{OpenAIError, Result};
use crate::models::agents::{Agent, CreateAgentRequest, UpdateAgentRequest};
use crate::models::shapes::{Deleted, Page};
use reqwest::header::{HeaderName, HeaderValue};

/// `OpenAI-Beta` value of the Agents API and its vaults
pub(crate) const AGENTS_BETA: &str = "agents=v1";

/// Agents API client
#[derive(Clone)]
pub struct AgentsApi {
    /// Sends requests with the beta header
    rest: Rest,
}

impl ApiClientConstructors for AgentsApi {
    fn from_http_client(http_client: HttpClient) -> Self {
        Self {
            rest: Rest::new(http_client, Some(AGENTS_BETA)),
        }
    }
}

endpoints! { AgentsApi {
    /// List agents
    list list_agents() -> Page<Agent> = ["agents"];
    /// Create a reusable agent. Credentials belong in a vault, not in the agent.
    post create_agent(; CreateAgentRequest) -> Agent = ["agents"];
    /// Retrieve an agent
    get retrieve_agent(agent_id) -> Agent = ["agents", agent_id];
    /// Update an agent. Fields that aren't set stay as they are.
    post update_agent(agent_id; UpdateAgentRequest) -> Agent = ["agents", agent_id];
    /// Delete an agent
    delete delete_agent(agent_id) -> Deleted = ["agents", agent_id];
} }

/// Pagination of lists that are read on with an opaque cursor
#[derive(Debug, Clone, Default)]
pub struct CursorListParams {
    /// Maximum number of items to return
    pub limit: Option<u32>,
    /// The `next` cursor of the previous page
    pub page: Option<String>,
}

impl CursorListParams {
    /// Write the settings as query parameters
    fn to_query(&self) -> crate::api::rest::Query {
        let mut query = Vec::new();
        if let Some(limit) = self.limit {
            query.push(("limit".to_string(), limit.to_string()));
        }
        if let Some(page) = &self.page {
            query.push(("page".to_string(), page.clone()));
        }
        query
    }
}

/// Set the `Idempotency-Key` header. Without a key the request is sent once, because the
/// API would carry out a repeated one again.
fn idempotency_key<'a>(request: ApiRequest<'a>, key: Option<&str>) -> Result<ApiRequest<'a>> {
    let Some(key) = key else {
        return Ok(request.without_retries());
    };
    let value = HeaderValue::from_str(key)
        .map_err(crate::invalid_request_err!("Invalid idempotency key: {}"))?;
    Ok(request.header(HeaderName::from_static("idempotency-key"), value))
}
