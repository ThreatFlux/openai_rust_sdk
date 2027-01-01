//! Models of the Decisions API: questions about an input, answered with probabilities

use crate::models::shapes::{Unmodeled, setters, text_or_list};
use crate::{De, Ser};
use serde_json::{Map, Value};

/// Asks one or more questions about an input.
///
/// ```rust
/// use openai_rust_sdk::models::decisions::{DecisionQuestion, DecisionRequest};
///
/// let request = DecisionRequest::new(
///     "gpt-6-luna",
///     "The package arrived with a broken screen.",
///     vec![
///         DecisionQuestion::predicate("Is an item damaged?").with_name("damaged"),
///         DecisionQuestion::choice("Which team handles it?", ["returns", "billing"]),
///     ],
/// );
/// # assert_eq!(request.questions.len(), 2);
/// ```
#[derive(Debug, Clone, Ser, De)]
#[non_exhaustive]
pub struct DecisionRequest {
    /// Model that answers. The API only takes `gpt-6-luna` so far.
    pub model: String,
    /// What the questions are about
    pub input: DecisionInput,
    /// 1 to 400 questions. The answers come back in the same order.
    pub questions: Vec<DecisionQuestion>,
    /// Your own opaque identifier of the end user
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub safety_identifier: Option<String>,
    /// Key that separates prompt caches
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt_cache_key: Option<String>,
    /// Prompt cache settings
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt_cache_options: Option<DecisionCacheOptions>,
    /// Further fields to send
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

impl DecisionRequest {
    /// Ask `questions` about `input`
    #[must_use]
    pub fn new(
        model: impl Into<String>,
        input: impl Into<DecisionInput>,
        questions: Vec<DecisionQuestion>,
    ) -> Self {
        Self {
            model: model.into(),
            input: input.into(),
            questions,
            safety_identifier: None,
            prompt_cache_key: None,
            prompt_cache_options: None,
            extra: Unmodeled::default(),
        }
    }
}

setters! {
    DecisionRequest {
        with_safety_identifier(safety_identifier: into String);
        with_prompt_cache_key(prompt_cache_key: into String);
        with_prompt_cache_options(prompt_cache_options: DecisionCacheOptions);
    }
}

/// Prompt cache settings of a decision
#[derive(Debug, Clone, Default, Ser, De)]
#[non_exhaustive]
pub struct DecisionCacheOptions {
    /// `implicit` (the default) lets the API add one cache breakpoint. `explicit`
    /// only uses the breakpoints set on content parts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<String>,
    /// Minimum lifetime of cache entries. The API only takes `30m` so far.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ttl: Option<String>,
}

setters! {
    DecisionCacheOptions {
        with_mode(mode: into String);
        with_ttl(ttl: into String);
    }
}

text_or_list! {
    /// What a decision is about: plain text, or messages and tool calls
    pub enum DecisionInput {
        /// Messages and tool calls
        Items(DecisionInputItem),
    }
}

text_or_list! {
    /// Plain text or content parts
    pub enum DecisionContent {
        /// Content parts
        Parts(DecisionPart),
    }
}

/// A message or tool call that a decision is about
#[derive(Debug, Clone, Ser, De)]
#[serde(tag = "type", rename_all = "snake_case")]
#[non_exhaustive]
pub enum DecisionInputItem {
    /// A message
    Message {
        /// Author: `user`, `developer`, `system` or `assistant`
        role: String,
        /// Text or content parts
        content: DecisionContent,
        /// Phase of an assistant message: `commentary` or `final_answer`
        #[serde(default, skip_serializing_if = "Option::is_none")]
        phase: Option<String>,
    },
    /// A function call the model made
    FunctionCall {
        /// ID that links the call to its output
        call_id: String,
        /// Name of the function
        name: String,
        /// Arguments as a JSON string
        arguments: String,
        /// Namespace of the function
        #[serde(default, skip_serializing_if = "Option::is_none")]
        namespace: Option<String>,
        /// ID of the item
        #[serde(default, skip_serializing_if = "Option::is_none")]
        id: Option<String>,
        /// Status: `in_progress`, `completed` or `incomplete`
        #[serde(default, skip_serializing_if = "Option::is_none")]
        status: Option<String>,
    },
    /// The output of a function call
    FunctionCallOutput {
        /// ID of the call this answers
        call_id: String,
        /// Text or content parts
        output: DecisionContent,
        /// ID of the item
        #[serde(default, skip_serializing_if = "Option::is_none")]
        id: Option<String>,
        /// Status: `in_progress`, `completed` or `incomplete`
        #[serde(default, skip_serializing_if = "Option::is_none")]
        status: Option<String>,
    },
    /// A custom tool call the model made
    CustomToolCall {
        /// ID that links the call to its output
        call_id: String,
        /// Name of the tool
        name: String,
        /// Input of the tool
        input: String,
        /// Namespace of the tool
        #[serde(default, skip_serializing_if = "Option::is_none")]
        namespace: Option<String>,
        /// ID of the item
        #[serde(default, skip_serializing_if = "Option::is_none")]
        id: Option<String>,
        /// Status: `in_progress`, `completed` or `incomplete`
        #[serde(default, skip_serializing_if = "Option::is_none")]
        status: Option<String>,
    },
    /// The output of a custom tool call
    CustomToolCallOutput {
        /// ID of the call this answers
        call_id: String,
        /// Text or content parts
        output: DecisionContent,
        /// ID of the item
        #[serde(default, skip_serializing_if = "Option::is_none")]
        id: Option<String>,
        /// Status: `in_progress`, `completed` or `incomplete`
        #[serde(default, skip_serializing_if = "Option::is_none")]
        status: Option<String>,
    },
    /// An item this SDK doesn't model, sent as given
    #[serde(untagged)]
    Other(Unmodeled<Value>),
}

impl DecisionInputItem {
    /// A message from `role`
    #[must_use]
    pub fn message(role: impl Into<String>, content: impl Into<DecisionContent>) -> Self {
        Self::Message {
            role: role.into(),
            content: content.into(),
            phase: None,
        }
    }

    /// A function call the model made, with its arguments as a JSON string
    #[must_use]
    pub fn function_call(
        call_id: impl Into<String>,
        name: impl Into<String>,
        arguments: impl Into<String>,
    ) -> Self {
        Self::FunctionCall {
            call_id: call_id.into(),
            name: name.into(),
            arguments: arguments.into(),
            namespace: None,
            id: None,
            status: None,
        }
    }

    /// The output of a function call
    #[must_use]
    pub fn function_call_output(
        call_id: impl Into<String>,
        output: impl Into<DecisionContent>,
    ) -> Self {
        Self::FunctionCallOutput {
            call_id: call_id.into(),
            output: output.into(),
            id: None,
            status: None,
        }
    }
}

/// One piece of content. Which parts are allowed depends on where they are used.
#[derive(Debug, Clone, Ser, De)]
#[serde(tag = "type", rename_all = "snake_case")]
#[non_exhaustive]
pub enum DecisionPart {
    /// Text
    InputText {
        /// The text
        text: String,
        /// Marks the end of a reusable prompt prefix: `{"mode": "explicit"}`
        #[serde(default, skip_serializing_if = "Option::is_none")]
        prompt_cache_breakpoint: Option<Value>,
    },
    /// An image
    InputImage {
        /// Public URL or base64 data URL
        image_url: String,
        /// Detail level: `low`, `high`, `auto` or `original`
        #[serde(default, skip_serializing_if = "Option::is_none")]
        detail: Option<String>,
        /// Marks the end of a reusable prompt prefix: `{"mode": "explicit"}`
        #[serde(default, skip_serializing_if = "Option::is_none")]
        prompt_cache_breakpoint: Option<Value>,
    },
    /// A JSON object, or a list of objects
    InputJson {
        /// The JSON
        data: Value,
    },
    /// Earlier text of the assistant
    OutputText {
        /// The text
        text: String,
    },
    /// An earlier refusal of the assistant
    Refusal {
        /// Text of the refusal
        refusal: String,
    },
    /// A part this SDK doesn't model, sent as given
    #[serde(untagged)]
    Other(Unmodeled<Value>),
}

impl DecisionPart {
    /// A text part
    #[must_use]
    pub fn text(text: impl Into<String>) -> Self {
        Self::InputText {
            text: text.into(),
            prompt_cache_breakpoint: None,
        }
    }

    /// An image part
    #[must_use]
    pub fn image(image_url: impl Into<String>) -> Self {
        Self::InputImage {
            image_url: image_url.into(),
            detail: None,
            prompt_cache_breakpoint: None,
        }
    }

    /// A JSON part
    #[must_use]
    pub const fn json(data: Value) -> Self {
        Self::InputJson { data }
    }
}

/// One question about the input
#[derive(Debug, Clone, Ser, De)]
#[non_exhaustive]
pub struct DecisionQuestion {
    /// Name that the answer repeats
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// What to decide, as text or as text, image and JSON parts
    pub instructions: DecisionContent,
    /// Kind of answer wanted
    #[serde(flatten)]
    pub kind: DecisionKind,
}

/// Kind of answer a question asks for
#[derive(Debug, Clone, Ser, De)]
#[serde(tag = "type", rename_all = "snake_case")]
#[non_exhaustive]
pub enum DecisionKind {
    /// The probability that a statement holds
    Predicate,
    /// One of 2 to 255 options
    Choice {
        /// The options. Each value must be unique.
        choices: Vec<DecisionChoice>,
    },
    /// A rating on ordered levels
    Score {
        /// The levels, in order
        levels: Vec<DecisionLevel>,
    },
}

impl DecisionQuestion {
    /// Ask whether something holds
    #[must_use]
    pub fn predicate(instructions: impl Into<DecisionContent>) -> Self {
        Self::new(instructions, DecisionKind::Predicate)
    }

    /// Ask to pick one of the options
    #[must_use]
    pub fn choice<C: Into<DecisionChoice>>(
        instructions: impl Into<DecisionContent>,
        choices: impl IntoIterator<Item = C>,
    ) -> Self {
        let choices = choices.into_iter().map(Into::into).collect();
        Self::new(instructions, DecisionKind::Choice { choices })
    }

    /// Ask for a rating on ordered levels
    #[must_use]
    pub fn score<L: Into<DecisionLevel>>(
        instructions: impl Into<DecisionContent>,
        levels: impl IntoIterator<Item = L>,
    ) -> Self {
        let levels = levels.into_iter().map(Into::into).collect();
        Self::new(instructions, DecisionKind::Score { levels })
    }

    /// Ask a question of any kind
    #[must_use]
    pub fn new(instructions: impl Into<DecisionContent>, kind: DecisionKind) -> Self {
        Self {
            name: None,
            instructions: instructions.into(),
            kind,
        }
    }
}

setters! {
    DecisionQuestion {
        with_name(name: into String);
    }
}

/// Value of an option. The text `"true"` and the boolean `true` are different values.
#[derive(Debug, Clone, PartialEq, Eq, Ser, De)]
#[serde(untagged)]
pub enum ChoiceValue {
    /// A text value
    Text(String),
    /// A boolean value
    Bool(bool),
}

impl From<&str> for ChoiceValue {
    fn from(value: &str) -> Self {
        Self::Text(value.to_string())
    }
}

impl From<String> for ChoiceValue {
    fn from(value: String) -> Self {
        Self::Text(value)
    }
}

impl From<bool> for ChoiceValue {
    fn from(value: bool) -> Self {
        Self::Bool(value)
    }
}

/// An option of a choice question
#[derive(Debug, Clone, Ser, De)]
#[non_exhaustive]
pub struct DecisionChoice {
    /// Value that the answer repeats
    pub value: ChoiceValue,
    /// What the option means
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

impl<T: Into<ChoiceValue>> From<T> for DecisionChoice {
    fn from(value: T) -> Self {
        Self {
            value: value.into(),
            description: None,
        }
    }
}

/// A level of a score question
#[derive(Debug, Clone, Ser, De)]
#[non_exhaustive]
pub struct DecisionLevel {
    /// Label that the answer repeats
    pub label: String,
    /// What the level means
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

impl<T: Into<String>> From<T> for DecisionLevel {
    fn from(label: T) -> Self {
        Self {
            label: label.into(),
            description: None,
        }
    }
}

setters! {
    DecisionChoice {
        with_description(description: into String);
    }
}

setters! {
    DecisionLevel {
        with_description(description: into String);
    }
}

/// Answers to a decision request
#[derive(Debug, Clone, Ser, De)]
pub struct DecisionResponse {
    /// Model that answered
    pub model: String,
    /// One answer per question, in the order of the questions
    pub answers: Vec<DecisionAnswer>,
    /// Token usage
    pub usage: DecisionUsage,
    /// Fields this SDK doesn't model
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

/// Answer to one question
#[derive(Debug, Clone, Ser, De)]
#[serde(tag = "type", rename_all = "snake_case")]
#[non_exhaustive]
pub enum DecisionAnswer {
    /// Answer to a predicate
    Predicate {
        /// Name of the question
        name: Option<String>,
        /// Probability that the statement holds, from 0 to 1
        probability: f64,
    },
    /// Answer to a choice
    Choice {
        /// Name of the question
        name: Option<String>,
        /// The chosen value
        choice: ChoiceValue,
        /// Probability of each option
        probabilities: Vec<ChoiceProbability>,
        /// Confidence in the choice
        confidence: f64,
    },
    /// Answer to a score
    Score {
        /// Name of the question
        name: Option<String>,
        /// The rating
        score: f64,
        /// Probability of each level
        probabilities: Vec<LevelProbability>,
        /// Confidence in the rating
        confidence: f64,
    },
    /// The model declined to answer this question. Others can still have answers.
    Refusal {
        /// Name of the question
        name: Option<String>,
    },
    /// An answer this SDK doesn't model, as received
    #[serde(untagged)]
    Other(Unmodeled<Value>),
}

impl DecisionAnswer {
    /// Name of the question, if it had one
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        match self {
            Self::Predicate { name, .. }
            | Self::Choice { name, .. }
            | Self::Score { name, .. }
            | Self::Refusal { name } => name.as_deref(),
            Self::Other(value) => value.get("name").and_then(Value::as_str),
        }
    }
}

/// Probability of one option
#[derive(Debug, Clone, Ser, De)]
pub struct ChoiceProbability {
    /// Value of the option
    pub value: ChoiceValue,
    /// Probability from 0 to 1
    pub probability: f64,
}

/// Probability of one level
#[derive(Debug, Clone, Ser, De)]
pub struct LevelProbability {
    /// Position of the level
    pub value: i64,
    /// Label of the level
    pub label: String,
    /// Probability from 0 to 1
    pub probability: f64,
}

/// Token usage of a decision
#[derive(Debug, Clone, Ser, De)]
pub struct DecisionUsage {
    /// Tokens of the input and the questions
    pub input_tokens: u64,
    /// How many input tokens were read from or written to the prompt cache
    #[serde(default)]
    pub input_tokens_details: DecisionInputTokenDetails,
    /// Tokens of the answers
    pub output_tokens: u64,
    /// Breakdown of the output tokens
    #[serde(default)]
    pub output_tokens_details: DecisionOutputTokenDetails,
    /// All tokens
    pub total_tokens: u64,
}

/// Breakdown of the input tokens
#[derive(Debug, Clone, Default, Ser, De)]
#[serde(default)]
pub struct DecisionInputTokenDetails {
    /// Tokens read from the prompt cache
    pub cached_tokens: u64,
    /// Tokens written to the prompt cache
    pub cache_write_tokens: u64,
}

/// Breakdown of the output tokens
#[derive(Debug, Clone, Default, Ser, De)]
#[serde(default)]
pub struct DecisionOutputTokenDetails {
    /// Tokens spent on reasoning
    pub reasoning_tokens: u64,
}
