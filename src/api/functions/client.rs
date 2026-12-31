use crate::api::base::HttpClient;
use crate::api::common::ApiClientConstructors;
use crate::api::custom_tools::CustomToolsApi;
use crate::error::Result;
use crate::models::functions::Tool;
use std::collections::HashMap;

use super::turns::TurnMemory;

/// Core function calling API for `OpenAI`
///
/// A clone shares the calls that wait for results, so either can answer them. The call history is
/// each client's own.
#[derive(Debug, Clone)]
pub struct FunctionsApi {
    /// HTTP client for API requests
    pub(crate) http_client: HttpClient,
    /// Custom tools registry
    pub(crate) custom_tools: CustomToolsApi,
    /// What this client did
    pub(crate) conversation_state: ConversationState,
    /// Replies whose calls wait for results
    pub(crate) turns: TurnMemory,
}

/// State management for function calling conversations
#[derive(Debug, Clone, Default)]
pub struct ConversationState {
    /// Completed function calls with results
    pub(crate) completed_calls: HashMap<String, crate::models::functions::FunctionCallOutput>,
    /// Function call history for context
    pub(crate) call_history: Vec<FunctionCallEvent>,
}

/// Events in the function calling lifecycle
#[derive(Debug, Clone)]
#[allow(clippy::enum_variant_names)]
pub enum FunctionCallEvent {
    /// A function call was initiated
    CallInitiated {
        /// When the call was initiated
        timestamp: u64,
        /// The function call details
        call: crate::models::functions::FunctionCall,
    },
    /// A function call was completed
    CallCompleted {
        /// When the call was completed
        timestamp: u64,
        /// The call ID
        call_id: String,
        /// The function result
        output: crate::models::functions::FunctionCallOutput,
    },
    /// A function call failed. The client doesn't record this: it only sends the results it gets.
    CallFailed {
        /// When the call failed
        timestamp: u64,
        /// The call ID
        call_id: String,
        /// Error message
        error: String,
    },
}

impl ApiClientConstructors for FunctionsApi {
    fn from_http_client(http_client: HttpClient) -> Self {
        Self {
            http_client,
            custom_tools: CustomToolsApi::new(),
            conversation_state: ConversationState::default(),
            turns: TurnMemory::default(),
        }
    }
}

impl FunctionsApi {
    /// Create a new functions API
    pub fn new(api_key: &str) -> Result<Self> {
        Self::with_base_url(api_key, "https://api.openai.com")
    }

    /// Create a new functions API with custom base URL
    pub fn with_base_url(api_key: &str, base_url: &str) -> Result<Self> {
        Ok(Self::from_http_client(
            HttpClient::builder(api_key)
                .base_url(base_url)
                .timeout(std::time::Duration::from_mins(2))
                .build()?,
        ))
    }

    /// Get API key
    #[must_use]
    pub fn api_key(&self) -> &str {
        self.http_client.api_key()
    }
}

/// Configuration for function calling
#[derive(Debug, Clone, Default)]
pub struct FunctionConfig {
    /// Tools available for calling
    pub tools: Vec<Tool>,
    /// Tool choice strategy
    pub tool_choice: Option<crate::models::functions::ToolChoice>,
    /// Whether to allow parallel function calls
    pub parallel_function_calls: Option<bool>,
    /// Strict mode for functions that don't set `strict` themselves. Off if absent.
    pub strict_mode: Option<bool>,
    /// Not sent, since the API can't limit function calls. Limit the rounds in your own loop.
    pub max_function_calls: Option<u32>,
}

impl FunctionConfig {
    /// Create a new function config
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Add tools to the configuration
    #[must_use]
    pub fn with_tools(mut self, tools: Vec<Tool>) -> Self {
        self.tools = tools;
        self
    }

    /// Set tool choice strategy
    #[must_use]
    pub fn with_tool_choice(mut self, choice: crate::models::functions::ToolChoice) -> Self {
        self.tool_choice = Some(choice);
        self
    }

    /// Enable/disable parallel function calls
    #[must_use]
    pub const fn with_parallel_calls(mut self, enabled: bool) -> Self {
        self.parallel_function_calls = Some(enabled);
        self
    }

    /// Enable/disable strict mode
    #[must_use]
    pub const fn with_strict_mode(mut self, enabled: bool) -> Self {
        self.strict_mode = Some(enabled);
        self
    }

    /// Set [`max_function_calls`](Self::max_function_calls), which has no effect on requests
    #[must_use]
    pub const fn with_max_calls(mut self, max: u32) -> Self {
        self.max_function_calls = Some(max);
        self
    }
}
