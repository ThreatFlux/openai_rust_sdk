//! What a caller sends into a session: messages, tool results, approvals and outcomes

use crate::models::shapes::{Secret, Unmodeled, setters, string_enum, text_or_list};
use crate::{De, Ser};
use serde_json::{Map, Value};

string_enum! {
    /// Answer to an approval request.
    pub enum ApprovalDecision {
        /// `approve`.
        Approve = "approve",
        /// `deny`.
        Deny = "deny",
        /// `cancel`.
        Cancel = "cancel",
    }
}

string_enum! {
    /// Whether an assistant message is commentary or the final answer.
    pub enum MessagePhase {
        /// `commentary`.
        Commentary = "commentary",
        /// `final_answer`.
        FinalAnswer = "final_answer",
    }
}

/// One piece of message, tool or reasoning content.
#[derive(Debug, Clone, Ser, De)]
#[serde(tag = "type")]
#[non_exhaustive]
pub enum ContentPart {
    /// Text input to the model.
    #[serde(rename = "input_text")]
    InputText {
        /// The text sent to the model.
        text: String,
    },
    /// Image input to the model.
    #[serde(rename = "input_image")]
    InputImage {
        /// The URL of the image sent to the model.
        image_url: String,
    },
    /// Text produced by the assistant.
    #[serde(rename = "output_text")]
    OutputText {
        /// The text produced by the assistant.
        text: String,
    },
    /// Encrypted content exchanged between agents.
    #[serde(rename = "encrypted_content")]
    EncryptedContent {
        /// The encrypted content payload.
        encrypted_content: String,
    },
    /// A reasoning summary content part.
    #[serde(rename = "summary_text")]
    SummaryText {
        /// The reasoning summary text.
        text: String,
    },
    /// A variant this SDK doesn't model, as received.
    #[serde(untagged)]
    Other(Unmodeled<Value>),
}

/// A user message submitted to a session.
#[derive(Debug, Clone, Ser, De)]
#[non_exhaustive]
pub struct InputMessage {
    /// The type of the input item. Always `message`.
    #[serde(rename = "type", default, skip_serializing_if = "Option::is_none")]
    pub type_field: Option<String>,
    /// The role of the message author. Always `user`.
    pub role: String,
    /// The content of the message.
    #[serde(default)]
    pub content: Vec<ContentPart>,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

impl InputMessage {
    /// Create it from the required fields.
    #[must_use]
    pub fn new(content: Vec<ContentPart>) -> Self {
        Self {
            type_field: None,
            role: "user".to_string(),
            content,
            extra: Unmodeled::default(),
        }
    }
}

/// An outcome is evaluated after successful root turns until its iteration limit is reached.
#[derive(Debug, Clone, Ser, De)]
#[non_exhaustive]
pub struct Outcome {
    /// Model that evaluates the outcome.
    pub model: String,
    /// What the outcome asks for.
    pub input: AgentContent,
    /// Maximum number of evaluations, from 1 to 10.
    pub max_iterations: u64,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

impl Outcome {
    /// Create it from the required fields.
    #[must_use]
    pub fn new(
        model: impl Into<String>,
        input: impl Into<AgentContent>,
        max_iterations: u64,
    ) -> Self {
        Self {
            model: model.into(),
            input: input.into(),
            max_iterations,
            extra: Unmodeled::default(),
        }
    }
}

/// Submits the result of a function call.
#[derive(Debug, Clone, Ser, De)]
#[non_exhaustive]
pub struct ToolResult {
    /// The ID of the turn that requested the function call.
    pub turn_id: String,
    /// The ID of the function call.
    pub call_id: String,
    /// Whether the function call succeeded.
    pub success: bool,
    /// The function result when the call succeeded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output: Option<AgentContent>,
    /// The error message when the call failed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

impl ToolResult {
    /// Create it from the required fields.
    #[must_use]
    pub fn new(turn_id: impl Into<String>, call_id: impl Into<String>, success: bool) -> Self {
        Self {
            turn_id: turn_id.into(),
            call_id: call_id.into(),
            success,
            output: None,
            error: None,
            extra: Unmodeled::default(),
        }
    }
}

setters! {
    ToolResult {
        with_output(output: into AgentContent);
        with_error(error: into String);
    }
}

/// Input submitted to an existing session.
#[derive(Debug, Clone, Ser, De)]
#[serde(tag = "type")]
#[non_exhaustive]
pub enum SessionInputEvent {
    /// Install an outcome for the current and subsequent turns, replacing any previous outcome.
    #[serde(rename = "agent.session.input.set_outcome")]
    SetOutcome {
        /// The outcome to work towards.
        outcome: Outcome,
    },
    /// Stop pending evaluations and leave the writer running.
    #[serde(rename = "agent.session.input.clear_outcome")]
    ClearOutcome,
    /// Responds to a pending MCP tool-call approval request.
    #[serde(rename = "agent.session.input.mcp_approval_request_result")]
    McpApprovalRequestResult {
        /// The opaque approval ID from the required action.
        request_id: String,
        /// The decision.
        response: McpApprovalResponse,
    },
    /// Responds to a pending Computer Use approval request.
    #[serde(rename = "agent.session.input.computer_use_approval_request_result")]
    ComputerUseApprovalRequestResult {
        /// The registered request ID from the required action.
        request_id: String,
        /// The response for this request type.
        response: ComputerUseResponse,
    },
    /// Adds one or more user messages and starts a turn.
    #[serde(rename = "agent.session.input.message")]
    Message {
        /// The user messages to add to the session.
        #[serde(default)]
        input: Vec<InputMessage>,
    },
    /// Cancels the session's active turn.
    #[serde(rename = "agent.session.input.cancel")]
    Cancel,
    /// Submits the result of a function call.
    #[serde(rename = "agent.session.input.tool_result")]
    ToolResult(ToolResult),
    /// A variant this SDK doesn't model, as received.
    #[serde(untagged)]
    Other(Unmodeled<Value>),
}

/// Answer to an MCP approval request.
#[derive(Debug, Clone, Ser, De)]
#[non_exhaustive]
pub struct McpApprovalResponse {
    /// The type of the object. Always `mcp_tool_call`.
    #[serde(rename = "type")]
    pub type_field: String,
    /// Cancel dismisses this request without cancelling the session or turn.
    pub decision: ApprovalDecision,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

impl McpApprovalResponse {
    /// Create it from the required fields.
    #[must_use]
    pub fn new(decision: ApprovalDecision) -> Self {
        Self {
            type_field: "mcp_tool_call".to_string(),
            decision,
            extra: Unmodeled::default(),
        }
    }
}

/// A control in a registered browser-login form.
#[derive(Debug, Clone, Ser, De)]
pub struct BrowserField {
    /// The field ID to submit as field_id in a fields entry.
    pub id: String,
    /// The label to display beside the control.
    pub label: String,
    /// The rendering type, such as email, password, or text.
    #[serde(rename = "type")]
    pub type_field: String,
    /// Whether this control requires a nonempty value.
    pub required: bool,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

/// A sign-in method and the fields that belong to it.
#[derive(Debug, Clone, Ser, De)]
pub struct BrowserOption {
    /// The option ID to submit as selected_option.
    pub id: String,
    /// The method label to display.
    pub label: String,
    /// IDs from the registered fields that this method accepts.
    #[serde(default)]
    pub field_ids: Vec<String>,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

/// One user-entered value, including non-password fields such as an email address.
#[derive(Debug, Clone, Ser, De)]
#[non_exhaustive]
pub struct BrowserFieldValue {
    /// The field ID from the required action.
    pub field_id: String,
    /// The value to enter into the registered control.
    pub value: Secret,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

impl BrowserFieldValue {
    /// Create it from the required fields.
    #[must_use]
    pub fn new(field_id: impl Into<String>, value: impl Into<Secret>) -> Self {
        Self {
            field_id: field_id.into(),
            value: value.into(),
            extra: Unmodeled::default(),
        }
    }
}

/// What a computer-use tool asks the user for.
#[derive(Debug, Clone, Ser, De)]
#[serde(tag = "type")]
#[non_exhaustive]
pub enum ComputerUseRequest {
    /// A registered form awaiting the application's response.
    #[serde(rename = "browser_authentication")]
    BrowserAuthentication(BrowserAuthenticationRequest),
    /// A browser origin awaiting the application's approval decision.
    #[serde(rename = "browser_origin_access")]
    BrowserOriginAccess {
        /// The browser's explanation for this request, or null when unavailable.
        #[serde(default)]
        reason: Option<String>,
        /// The origin the browser needs permission to access.
        origin: String,
    },
    /// A variant this SDK doesn't model, as received.
    #[serde(untagged)]
    Other(Unmodeled<Value>),
}

/// A registered form awaiting the application's response.
#[derive(Debug, Clone, Ser, De)]
pub struct BrowserAuthenticationRequest {
    /// Why the agent needs the user to sign in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// The registered form or frame origin where values will be entered.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub credential_origin: Option<String>,
    /// Controls to render. All submitted values are sensitive.
    #[serde(default)]
    pub fields: Vec<BrowserField>,
    /// Sign-in methods. Empty for a plain form.
    #[serde(default)]
    pub options: Vec<BrowserOption>,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

text_or_list! {
    /// Plain text or a list of content parts
    pub enum AgentContent {
        /// Content parts
        Parts(ContentPart),
    }
}

impl ContentPart {
    /// A text part of a user message
    #[must_use]
    pub fn input_text(text: impl Into<String>) -> Self {
        Self::InputText { text: text.into() }
    }

    /// An image part of a user message, as a URL or data URL
    #[must_use]
    pub fn input_image(image_url: impl Into<String>) -> Self {
        Self::InputImage {
            image_url: image_url.into(),
        }
    }
}

impl InputMessage {
    /// A user message with one text part
    #[must_use]
    pub fn text(text: impl Into<String>) -> Self {
        Self::new(vec![ContentPart::input_text(text)])
    }
}

impl SessionInputEvent {
    /// A user message with one text part
    #[must_use]
    pub fn message(text: impl Into<String>) -> Self {
        Self::Message {
            input: vec![InputMessage::text(text)],
        }
    }
}

text_or_list! {
    /// First input of a new session: plain text, or earlier messages and tool calls
    pub enum SessionInput {
        /// Messages and tool calls to start from
        Items(SessionItemInput),
    }
}

/// An earlier message or tool call that a new session starts from
#[derive(Debug, Clone, Ser, De)]
#[serde(tag = "type", rename_all = "snake_case")]
#[non_exhaustive]
pub enum SessionItemInput {
    /// A message
    Message {
        /// Author: `user`, `developer` or `assistant`
        role: String,
        /// Text or content parts. Developer messages take text only.
        content: AgentContent,
        /// Phase of an assistant message
        #[serde(default, skip_serializing_if = "Option::is_none")]
        phase: Option<MessagePhase>,
    },
    /// A function call the model made
    FunctionCall {
        /// ID that links the call to its output
        call_id: String,
        /// Name of the function
        name: String,
        /// Arguments as a JSON string
        arguments: String,
    },
    /// The output of a function call
    FunctionCallOutput {
        /// ID of the call this answers
        call_id: String,
        /// Output text
        output: String,
    },
    /// An item this SDK doesn't model, as received
    #[serde(untagged)]
    Other(Unmodeled<Value>),
}

/// Answer to a computer-use approval request
#[derive(Debug, Clone, Ser, De)]
#[serde(tag = "type", rename_all = "snake_case")]
#[non_exhaustive]
pub enum ComputerUseResponse {
    /// Sign-in details for a website, or a refusal to give them
    BrowserAuthentication {
        /// `submit` or `cancel`
        action: String,
        /// Values for the requested fields. Replies leave them out.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        fields: Option<Vec<BrowserFieldValue>>,
        /// ID of the chosen sign-in option
        #[serde(default, skip_serializing_if = "Option::is_none")]
        selected_option: Option<String>,
    },
    /// Whether the browser may open a website
    BrowserOriginAccess {
        /// The decision
        decision: ApprovalDecision,
    },
    /// An answer this SDK doesn't model, as received
    #[serde(untagged)]
    Other(Unmodeled<Value>),
}

impl ComputerUseResponse {
    /// Submit sign-in details
    #[must_use]
    pub fn submit(fields: Vec<BrowserFieldValue>) -> Self {
        Self::BrowserAuthentication {
            action: "submit".to_string(),
            fields: Some(fields),
            selected_option: None,
        }
    }

    /// Refuse to give sign-in details
    #[must_use]
    pub fn cancel() -> Self {
        Self::BrowserAuthentication {
            action: "cancel".to_string(),
            fields: None,
            selected_option: None,
        }
    }
}
