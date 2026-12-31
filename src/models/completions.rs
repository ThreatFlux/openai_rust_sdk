//! Models of the legacy Completions API (`POST /v1/completions`)

use crate::models::chat_completions::CompletionUsage;
use crate::models::shapes::{Unmodeled, setters};
use crate::{De, Ser};
use serde_json::{Map, Value};
use std::collections::HashMap;

/// Asks a legacy completion model to continue a prompt
#[derive(Debug, Clone, Ser, De)]
#[non_exhaustive]
pub struct CompletionRequest {
    /// Model. OpenAI's own base models for this endpoint have shut down.
    pub model: String,
    /// The prompt or prompts
    pub prompt: CompletionPrompt,
    /// How many completions to generate, of which the best `n` are returned
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub best_of: Option<u32>,
    /// Return the prompt in front of the completion
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub echo: Option<bool>,
    /// Penalty for tokens by how often they appeared, from -2 to 2
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frequency_penalty: Option<f64>,
    /// Change of likelihood by token ID, from -100 to 100
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub logit_bias: Option<HashMap<String, i32>>,
    /// How many of the most likely tokens to return log probabilities for, up to 5
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub logprobs: Option<u32>,
    /// Maximum number of tokens to generate
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_tokens: Option<u32>,
    /// How many completions to return for each prompt
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub n: Option<u32>,
    /// Penalty for tokens that appeared at all, from -2 to 2
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub presence_penalty: Option<f64>,
    /// Seed for repeatable sampling, on a best-effort basis
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seed: Option<i64>,
    /// Up to 4 sequences at which to stop
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stop: Option<Vec<String>>,
    /// Text that comes after the completion. Only `gpt-3.5-turbo-instruct` takes it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub suffix: Option<String>,
    /// Sampling temperature, from 0 to 2
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub temperature: Option<f64>,
    /// Nucleus sampling share, from 0 to 1
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub top_p: Option<f64>,
    /// Your own identifier of the end user
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user: Option<String>,
    /// Further fields to send, such as `stream_options`
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

impl CompletionRequest {
    /// Continue `prompt` with `model`
    #[must_use]
    pub fn new(model: impl Into<String>, prompt: impl Into<CompletionPrompt>) -> Self {
        Self {
            model: model.into(),
            prompt: prompt.into(),
            best_of: None,
            echo: None,
            frequency_penalty: None,
            logit_bias: None,
            logprobs: None,
            max_tokens: None,
            n: None,
            presence_penalty: None,
            seed: None,
            stop: None,
            suffix: None,
            temperature: None,
            top_p: None,
            user: None,
            extra: Unmodeled::default(),
        }
    }
}

setters! {
    CompletionRequest {
        with_best_of(best_of: u32);
        with_echo(echo: bool);
        with_frequency_penalty(frequency_penalty: f64);
        with_logit_bias(logit_bias: HashMap<String, i32>);
        with_logprobs(logprobs: u32);
        with_max_tokens(max_tokens: u32);
        with_n(n: u32);
        with_presence_penalty(presence_penalty: f64);
        with_seed(seed: i64);
        with_stop(stop: Vec<String>);
        with_suffix(suffix: into String);
        with_temperature(temperature: f64);
        with_top_p(top_p: f64);
        with_user(user: into String);
    }
}

/// Prompt of a legacy completion
#[derive(Debug, Clone, PartialEq, Eq, Ser, De)]
#[serde(untagged)]
pub enum CompletionPrompt {
    /// One text
    Text(String),
    /// Several texts, each completed on its own
    Texts(Vec<String>),
    /// One text as token IDs
    Tokens(Vec<u32>),
    /// Several texts as token IDs
    TokenLists(Vec<Vec<u32>>),
}

impl From<&str> for CompletionPrompt {
    fn from(text: &str) -> Self {
        Self::Text(text.to_string())
    }
}

impl From<String> for CompletionPrompt {
    fn from(text: String) -> Self {
        Self::Text(text)
    }
}

impl From<Vec<String>> for CompletionPrompt {
    fn from(texts: Vec<String>) -> Self {
        Self::Texts(texts)
    }
}

/// A legacy completion, or one part of a streamed one
#[derive(Debug, Clone, Ser, De)]
pub struct Completion {
    /// ID of the completion
    pub id: String,
    /// Object type, always `text_completion`
    pub object: String,
    /// Creation time as a Unix timestamp
    pub created: u64,
    /// Model that answered
    pub model: String,
    /// The completions. The last part of a stream can have none.
    #[serde(default)]
    pub choices: Vec<CompletionChoice>,
    /// Backend configuration that answered
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub system_fingerprint: Option<String>,
    /// Token usage. In a stream it only comes with `stream_options.include_usage`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage: Option<CompletionUsage>,
    /// Fields this SDK doesn't model
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

/// One text of a legacy completion
#[derive(Debug, Clone, Ser, De)]
pub struct CompletionChoice {
    /// The generated text
    pub text: String,
    /// Position in the list of completions
    pub index: u32,
    /// Why the model stopped: `stop`, `length` or `content_filter`
    #[serde(default)]
    pub finish_reason: Option<String>,
    /// Log probabilities, if they were asked for
    #[serde(default)]
    pub logprobs: Option<CompletionLogprobs>,
}

/// Log probabilities of a legacy completion, one entry per token
#[derive(Debug, Clone, Default, Ser, De)]
#[serde(default)]
pub struct CompletionLogprobs {
    /// The tokens
    pub tokens: Vec<String>,
    /// Log probability of each token. The first token of an echoed prompt has none.
    pub token_logprobs: Vec<Option<f64>>,
    /// Log probabilities of the most likely tokens
    pub top_logprobs: Option<Vec<Option<HashMap<String, f64>>>>,
    /// Start of each token in the text
    pub text_offset: Vec<u64>,
}
