//! ChatKit threads and their items

use crate::models::shapes::{Unmodeled, string_enum};
use crate::{De, Ser};
use serde_json::{Map, Value};

/// Whether a thread accepts new messages.
#[derive(Debug, Clone, Ser, De)]
#[serde(tag = "type")]
#[non_exhaustive]
pub enum ChatKitThreadStatus {
    /// Indicates that a thread is active.
    #[serde(rename = "active")]
    Active,
    /// Indicates that a thread is locked and cannot accept new input.
    #[serde(rename = "locked")]
    Locked {
        /// Why the thread is in this state.
        #[serde(default)]
        reason: Option<String>,
    },
    /// Indicates that a thread has been closed.
    #[serde(rename = "closed")]
    Closed {
        /// Why the thread is in this state.
        #[serde(default)]
        reason: Option<String>,
    },
    /// A variant this SDK doesn't model, as received.
    #[serde(untagged)]
    Other(Unmodeled<Value>),
}

/// Represents a ChatKit thread and its current status.
#[derive(Debug, Clone, Ser, De)]
pub struct ChatKitThread {
    /// Identifier of the thread.
    pub id: String,
    /// Type discriminator that is always `chatkit.thread`.
    pub object: String,
    /// Unix timestamp (in seconds) for when the thread was created.
    pub created_at: u64,
    /// Title.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// Current status for the thread. Defaults to `active` for newly created threads.
    pub status: ChatKitThreadStatus,
    /// Free-form string that identifies your end user who owns the thread.
    pub user: String,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

/// An item of a thread.
#[derive(Debug, Clone, Ser, De)]
#[serde(tag = "type")]
#[non_exhaustive]
pub enum ChatKitThreadItem {
    /// User-authored messages within a thread.
    #[serde(rename = "chatkit.user_message")]
    UserMessage(UserMessageItem),
    /// Assistant-authored message within a thread.
    #[serde(rename = "chatkit.assistant_message")]
    AssistantMessage(AssistantMessageItem),
    /// Thread item that renders a widget payload.
    #[serde(rename = "chatkit.widget")]
    Widget(WidgetItem),
    /// Record of a client side tool invocation initiated by the assistant.
    #[serde(rename = "chatkit.client_tool_call")]
    ClientToolCall(ClientToolCallItem),
    /// Task emitted by the workflow to show progress and status updates.
    #[serde(rename = "chatkit.task")]
    Task(TaskItem),
    /// Collection of workflow tasks grouped together in the thread.
    #[serde(rename = "chatkit.task_group")]
    TaskGroup(TaskGroupItem),
    /// A variant this SDK doesn't model, as received.
    #[serde(untagged)]
    Other(Unmodeled<Value>),
}

/// User-authored messages within a thread.
#[derive(Debug, Clone, Ser, De)]
pub struct UserMessageItem {
    /// Identifier of the thread item.
    pub id: String,
    /// Type discriminator that is always `chatkit.thread_item`.
    pub object: String,
    /// Unix timestamp (in seconds) for when the item was created.
    pub created_at: u64,
    /// Identifier of the parent thread.
    pub thread_id: String,
    /// Ordered content elements supplied by the user.
    #[serde(default)]
    pub content: Vec<UserMessageContent>,
    /// Attachments associated with the user message. Defaults to an empty list.
    #[serde(default)]
    pub attachments: Vec<ThreadAttachment>,
    /// Model and tool the user picked for this message.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inference_options: Option<InferenceOptions>,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

/// A part of a user message.
#[derive(Debug, Clone, Ser, De)]
#[serde(tag = "type")]
#[non_exhaustive]
pub enum UserMessageContent {
    /// Text block that a user contributed to the thread.
    #[serde(rename = "input_text")]
    InputText {
        /// Plain-text content supplied by the user.
        text: String,
    },
    /// Quoted snippet that the user referenced in their message.
    #[serde(rename = "quoted_text")]
    QuotedText {
        /// Quoted text content.
        text: String,
    },
    /// A variant this SDK doesn't model, as received.
    #[serde(untagged)]
    Other(Unmodeled<Value>),
}

string_enum! {
    /// Kind of attachment.
    pub enum AttachmentType {
        /// `image`.
        Image = "image",
        /// `file`.
        File = "file",
    }
}

/// Attachment metadata included on thread items.
#[derive(Debug, Clone, Ser, De)]
pub struct ThreadAttachment {
    /// Attachment discriminator.
    #[serde(rename = "type")]
    pub type_field: AttachmentType,
    /// Identifier for the attachment.
    pub id: String,
    /// Original display name for the attachment.
    pub name: String,
    /// MIME type of the attachment.
    pub mime_type: String,
    /// URL of a preview image.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preview_url: Option<String>,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

/// Model and tool overrides applied when generating the assistant response.
#[derive(Debug, Clone, Ser, De)]
pub struct InferenceOptions {
    /// Tool the message must use.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_choice: Option<InferenceToolChoice>,
    /// Model the message goes to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

/// Tool selection that the assistant should honor when executing the item.
#[derive(Debug, Clone, Ser, De)]
pub struct InferenceToolChoice {
    /// Identifier of the requested tool.
    pub id: String,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

/// Assistant-authored message within a thread.
#[derive(Debug, Clone, Ser, De)]
pub struct AssistantMessageItem {
    /// Identifier of the thread item.
    pub id: String,
    /// Type discriminator that is always `chatkit.thread_item`.
    pub object: String,
    /// Unix timestamp (in seconds) for when the item was created.
    pub created_at: u64,
    /// Identifier of the parent thread.
    pub thread_id: String,
    /// Ordered assistant response segments.
    #[serde(default)]
    pub content: Vec<AssistantText>,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

/// Assistant response text accompanied by optional annotations.
#[derive(Debug, Clone, Ser, De)]
pub struct AssistantText {
    /// Type discriminator that is always `output_text`.
    #[serde(rename = "type")]
    pub type_field: String,
    /// Assistant generated text.
    pub text: String,
    /// Ordered list of annotations attached to the response text.
    #[serde(default)]
    pub annotations: Vec<TextAnnotation>,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

/// A source that an assistant text cites.
#[derive(Debug, Clone, Ser, De)]
#[serde(tag = "type")]
#[non_exhaustive]
pub enum TextAnnotation {
    /// Annotation that references an uploaded file.
    #[serde(rename = "file")]
    File {
        /// File attachment referenced by the annotation.
        source: FileSource,
    },
    /// Annotation that references a URL.
    #[serde(rename = "url")]
    Url {
        /// URL referenced by the annotation.
        source: UrlSource,
    },
    /// A variant this SDK doesn't model, as received.
    #[serde(untagged)]
    Other(Unmodeled<Value>),
}

/// Attachment source referenced by an annotation.
#[derive(Debug, Clone, Ser, De)]
pub struct FileSource {
    /// Type discriminator that is always `file`.
    #[serde(rename = "type")]
    pub type_field: String,
    /// Filename referenced by the annotation.
    pub filename: String,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

/// URL backing an annotation entry.
#[derive(Debug, Clone, Ser, De)]
pub struct UrlSource {
    /// Type discriminator that is always `url`.
    #[serde(rename = "type")]
    pub type_field: String,
    /// URL referenced by the annotation.
    pub url: String,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

/// Thread item that renders a widget payload.
#[derive(Debug, Clone, Ser, De)]
pub struct WidgetItem {
    /// Identifier of the thread item.
    pub id: String,
    /// Type discriminator that is always `chatkit.thread_item`.
    pub object: String,
    /// Unix timestamp (in seconds) for when the item was created.
    pub created_at: u64,
    /// Identifier of the parent thread.
    pub thread_id: String,
    /// Serialized widget payload rendered in the UI.
    pub widget: String,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

string_enum! {
    /// State of a client tool call.
    pub enum ClientToolCallStatus {
        /// `in_progress`.
        InProgress = "in_progress",
        /// `completed`.
        Completed = "completed",
    }
}

/// Record of a client side tool invocation initiated by the assistant.
#[derive(Debug, Clone, Ser, De)]
pub struct ClientToolCallItem {
    /// Identifier of the thread item.
    pub id: String,
    /// Type discriminator that is always `chatkit.thread_item`.
    pub object: String,
    /// Unix timestamp (in seconds) for when the item was created.
    pub created_at: u64,
    /// Identifier of the parent thread.
    pub thread_id: String,
    /// Execution status for the tool call.
    pub status: ClientToolCallStatus,
    /// Identifier for the client tool call.
    pub call_id: String,
    /// Tool name that was invoked.
    pub name: String,
    /// JSON-encoded arguments that were sent to the tool.
    pub arguments: String,
    /// Output of the tool.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output: Option<String>,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

string_enum! {
    /// Kind of task.
    pub enum TaskType {
        /// `custom`.
        Custom = "custom",
        /// `thought`.
        Thought = "thought",
    }
}

/// Task emitted by the workflow to show progress and status updates.
#[derive(Debug, Clone, Ser, De)]
pub struct TaskItem {
    /// Identifier of the thread item.
    pub id: String,
    /// Type discriminator that is always `chatkit.thread_item`.
    pub object: String,
    /// Unix timestamp (in seconds) for when the item was created.
    pub created_at: u64,
    /// Identifier of the parent thread.
    pub thread_id: String,
    /// Subtype for the task.
    pub task_type: TaskType,
    /// Heading.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heading: Option<String>,
    /// Summary.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

/// Collection of workflow tasks grouped together in the thread.
#[derive(Debug, Clone, Ser, De)]
pub struct TaskGroupItem {
    /// Identifier of the thread item.
    pub id: String,
    /// Type discriminator that is always `chatkit.thread_item`.
    pub object: String,
    /// Unix timestamp (in seconds) for when the item was created.
    pub created_at: u64,
    /// Identifier of the parent thread.
    pub thread_id: String,
    /// Tasks included in the group.
    #[serde(default)]
    pub tasks: Vec<GroupedTask>,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

/// Task entry that appears within a TaskGroup.
#[derive(Debug, Clone, Ser, De)]
pub struct GroupedTask {
    /// Subtype for the grouped task.
    #[serde(rename = "type")]
    pub type_field: TaskType,
    /// Heading.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heading: Option<String>,
    /// Summary.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}
