//! Items of a Realtime conversation

use crate::models::shapes::{Unmodeled, string_enum};
use crate::models::wire::object;
use crate::{De, Ser};
use base64::Engine as _;
use serde_json::{Map, Value};

string_enum! {
    /// Who a message is from
    pub enum RealtimeRole {
        /// System message
        System = "system",
        /// Developer message, accepted in the input of a single response
        Developer = "developer",
        /// User
        User = "user",
        /// Model
        Assistant = "assistant",
    }

    /// State of an item. It has no effect on the conversation.
    pub enum RealtimeItemStatus {
        /// Finished
        Completed = "completed",
        /// Cut off
        Incomplete = "incomplete",
        /// Still being written
        InProgress = "in_progress",
    }
}

/// Content of a message
#[derive(Debug, Clone, PartialEq, Eq, Ser, De)]
#[serde(tag = "type", rename_all = "snake_case")]
#[non_exhaustive]
pub enum RealtimeContent {
    /// Text for the model
    InputText {
        /// The text
        text: String,
    },
    /// Audio for the model
    InputAudio {
        /// Base64 audio in the session's input format. The server leaves it out except in
        /// `conversation.item.retrieved`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        audio: Option<String>,
        /// Transcript for reference, which the model doesn't see
        #[serde(default, skip_serializing_if = "Option::is_none")]
        transcript: Option<String>,
    },
    /// Image for the model
    InputImage {
        /// PNG or JPEG as a base64 data URL
        #[serde(default, skip_serializing_if = "Option::is_none")]
        image_url: Option<String>,
        /// Detail level: `auto`, `low` or `high`
        #[serde(default, skip_serializing_if = "Option::is_none")]
        detail: Option<String>,
    },
    /// Text by the model
    OutputText {
        /// The text
        #[serde(default)]
        text: String,
    },
    /// Speech by the model
    OutputAudio {
        /// Base64 audio in the session's output format, usually left out by the server
        #[serde(default, skip_serializing_if = "Option::is_none")]
        audio: Option<String>,
        /// What the model said
        #[serde(default, skip_serializing_if = "Option::is_none")]
        transcript: Option<String>,
    },
    /// Content this SDK doesn't model
    #[serde(untagged)]
    Other(Unmodeled<Value>),
}

impl RealtimeContent {
    /// Text for the model
    pub fn text(text: impl Into<String>) -> Self {
        Self::InputText { text: text.into() }
    }

    /// Audio for the model, as raw bytes in the session's input format
    pub fn audio(audio: impl AsRef<[u8]>) -> Self {
        Self::InputAudio {
            audio: Some(base64::engine::general_purpose::STANDARD.encode(audio)),
            transcript: None,
        }
    }

    /// An image as a base64 data URL.
    /// [`FilePart::to_data_url`](crate::api::multipart::FilePart::to_data_url) makes one.
    pub fn image(data_url: impl Into<String>) -> Self {
        Self::InputImage {
            image_url: Some(data_url.into()),
            detail: None,
        }
    }
}

object! {
    /// A message
    RealtimeMessage {
        /// Who the message is from
        role: RealtimeRole,
        /// Content parts
        content: Vec<RealtimeContent>,
        @optional {
            /// Item ID, which you may choose yourself
            id: String,
            /// Object type, always `realtime.item`
            object: String,
            /// State
            status: RealtimeItemStatus,
        }
    }
}

object! {
    /// The model calls one of your functions
    RealtimeFunctionCall {
        /// Name of the function
        name: String,
        /// Arguments as JSON text
        arguments: String,
        @optional {
            /// Item ID
            id: String,
            /// Object type, always `realtime.item`
            object: String,
            /// State
            status: RealtimeItemStatus,
            /// ID to answer the call with
            call_id: String,
        }
    }
}

object! {
    /// Your answer to a function call
    RealtimeFunctionCallOutput {
        /// ID of the call
        call_id: String,
        /// Result as free text
        output: String,
        @optional {
            /// Item ID
            id: String,
            /// Object type, always `realtime.item`
            object: String,
            /// State
            status: RealtimeItemStatus,
        }
    }
}

object! {
    /// The model asks for your approval of an MCP call
    RealtimeMcpApprovalRequest {
        /// ID to answer the request with
        id: String,
        /// Label of the MCP server
        server_label: String,
        /// Name of the tool
        name: String,
        /// Arguments as JSON text
        arguments: String,
    }
}

object! {
    /// Your answer to an approval request
    RealtimeMcpApprovalResponse {
        /// Unique ID of this answer
        id: String,
        /// ID of the request
        approval_request_id: String,
        /// Whether the call may go ahead
        approve: bool,
        @optional {
            /// Reason
            reason: String,
        }
    }
}

object! {
    /// A tool of an MCP server
    RealtimeMcpToolInfo {
        /// Name of the tool
        name: String,
        /// JSON Schema of the arguments
        input_schema: Value,
        @optional {
            /// Description
            description: String,
            /// Annotations of the server
            annotations: Value,
        }
    }
}

object! {
    /// Tools found on an MCP server
    RealtimeMcpListTools {
        /// Label of the MCP server
        server_label: String,
        /// The tools
        tools: Vec<RealtimeMcpToolInfo>,
        @optional {
            /// Item ID
            id: String,
        }
    }
}

object! {
    /// Why an MCP call failed
    RealtimeMcpError {
        /// `protocol_error`, `tool_execution_error` or `http_error`
        #[serde(rename = "type")]
        error_type: String,
        /// Description
        message: String,
        @optional {
            /// Protocol or HTTP error code
            code: i64,
        }
    }
}

object! {
    /// A call the API made to an MCP server
    RealtimeMcpCall {
        /// Item ID
        id: String,
        /// Label of the MCP server
        server_label: String,
        /// Name of the tool
        name: String,
        /// Arguments as JSON text
        arguments: String,
        @optional {
            /// Approval request that allowed the call
            approval_request_id: String,
            /// Result
            output: String,
            /// Error, if the call failed
            error: RealtimeMcpError,
        }
    }
}

/// An item of a conversation, or of the input of a single response
#[derive(Debug, Clone, PartialEq, Ser, De)]
#[serde(tag = "type", rename_all = "snake_case")]
#[non_exhaustive]
pub enum RealtimeItem {
    /// Message
    Message(RealtimeMessage),
    /// Call of one of your functions
    FunctionCall(RealtimeFunctionCall),
    /// Your answer to a function call
    FunctionCallOutput(RealtimeFunctionCallOutput),
    /// Request to approve an MCP call
    McpApprovalRequest(RealtimeMcpApprovalRequest),
    /// Your answer to an approval request
    McpApprovalResponse(RealtimeMcpApprovalResponse),
    /// Tools found on an MCP server
    McpListTools(RealtimeMcpListTools),
    /// Call to an MCP server
    McpCall(RealtimeMcpCall),
    /// Refers to an item of the session. Only for the input of a single response.
    ItemReference {
        /// ID of the item
        id: String,
    },
    /// An item this SDK doesn't model
    #[serde(untagged)]
    Other(Unmodeled<Value>),
}

impl RealtimeItem {
    /// A message
    #[must_use]
    pub fn message(role: RealtimeRole, content: Vec<RealtimeContent>) -> Self {
        Self::Message(RealtimeMessage {
            role,
            content,
            id: None,
            object: None,
            status: None,
            extra: Unmodeled::default(),
        })
    }

    /// A text message from the user
    pub fn user_text(text: impl Into<String>) -> Self {
        Self::message(RealtimeRole::User, vec![RealtimeContent::text(text)])
    }

    /// A system message
    pub fn system_text(text: impl Into<String>) -> Self {
        Self::message(RealtimeRole::System, vec![RealtimeContent::text(text)])
    }

    /// An earlier text message of the model, to fill in the conversation's history
    pub fn assistant_text(text: impl Into<String>) -> Self {
        let text = text.into();
        Self::message(
            RealtimeRole::Assistant,
            vec![RealtimeContent::OutputText { text }],
        )
    }

    /// The answer to a function call
    pub fn function_output(call_id: impl Into<String>, output: impl Into<String>) -> Self {
        Self::FunctionCallOutput(RealtimeFunctionCallOutput {
            call_id: call_id.into(),
            output: output.into(),
            id: None,
            object: None,
            status: None,
            extra: Unmodeled::default(),
        })
    }

    /// The answer to an approval request. `id` is a unique ID of your choice.
    pub fn mcp_approval(
        id: impl Into<String>,
        approval_request_id: impl Into<String>,
        approve: bool,
    ) -> Self {
        Self::McpApprovalResponse(RealtimeMcpApprovalResponse {
            id: id.into(),
            approval_request_id: approval_request_id.into(),
            approve,
            reason: None,
            extra: Unmodeled::default(),
        })
    }

    /// ID of the item, if it has one
    #[must_use]
    pub fn id(&self) -> Option<&str> {
        match self {
            Self::Message(item) => item.id.as_deref(),
            Self::FunctionCall(item) => item.id.as_deref(),
            Self::FunctionCallOutput(item) => item.id.as_deref(),
            Self::McpListTools(item) => item.id.as_deref(),
            Self::McpApprovalRequest(item) => Some(&item.id),
            Self::McpApprovalResponse(item) => Some(&item.id),
            Self::McpCall(item) => Some(&item.id),
            Self::ItemReference { id } => Some(id),
            Self::Other(item) => item.get("id").and_then(Value::as_str),
        }
    }
}
