//! Payloads of the stream events that hosted tools, audio and annotations send

use super::Annotation;
use crate::models::wire::reply;
use crate::{De, Ser};

reply! {
    /// A hosted tool call moved on to the state that the event names.
    ToolCallProgress {
        /// ID of the call's output item
        item_id: String,
        /// Index of the output item
        output_index: u32,
        /// Position of the event in the stream
        #[serde(default, skip_serializing_if = "Option::is_none")]
        sequence_number: Option<u64>,
    }
}

reply! {
    /// A fragment of code or arguments that the model writes for a hosted tool.
    ToolCallDelta {
        /// ID of the call's output item
        item_id: String,
        /// Index of the output item
        output_index: u32,
        /// Text to append
        delta: String,
        /// Position of the event in the stream
        #[serde(default, skip_serializing_if = "Option::is_none")]
        sequence_number: Option<u64>,
    }
}

reply! {
    /// The complete code of a code interpreter call.
    CodeInterpreterCode {
        /// ID of the call's output item
        item_id: String,
        /// Index of the output item
        output_index: u32,
        /// Complete code
        code: String,
        /// Position of the event in the stream
        #[serde(default, skip_serializing_if = "Option::is_none")]
        sequence_number: Option<u64>,
    }
}

reply! {
    /// The complete arguments of an MCP call.
    McpCallArguments {
        /// ID of the call's output item
        item_id: String,
        /// Index of the output item
        output_index: u32,
        /// Arguments as a JSON string
        arguments: String,
        /// Position of the event in the stream
        #[serde(default, skip_serializing_if = "Option::is_none")]
        sequence_number: Option<u64>,
    }
}

reply! {
    /// A preview of an image that is still being generated.
    PartialImage {
        /// ID of the call's output item
        item_id: String,
        /// Index of the output item
        output_index: u32,
        /// Index of the preview, from 0
        partial_image_index: u32,
        /// Image data in Base64
        partial_image_b64: String,
        /// Image size
        #[serde(default, skip_serializing_if = "Option::is_none")]
        size: Option<String>,
        /// Image quality
        #[serde(default, skip_serializing_if = "Option::is_none")]
        quality: Option<String>,
        /// Background setting
        #[serde(default, skip_serializing_if = "Option::is_none")]
        background: Option<String>,
        /// File format
        #[serde(default, skip_serializing_if = "Option::is_none")]
        output_format: Option<String>,
        /// Position of the event in the stream
        #[serde(default, skip_serializing_if = "Option::is_none")]
        sequence_number: Option<u64>,
    }
}

reply! {
    /// A citation was added to output text.
    AnnotationAdded {
        /// ID of the message
        item_id: String,
        /// Index of the output item
        output_index: u32,
        /// Index of the content part
        content_index: u32,
        /// Index of the annotation in the part
        annotation_index: u32,
        /// The annotation
        #[serde(default)]
        annotation: Option<Annotation>,
        /// Position of the event in the stream
        #[serde(default, skip_serializing_if = "Option::is_none")]
        sequence_number: Option<u64>,
    }
}

reply! {
    /// A piece of the audio in Base64, or of its transcript.
    AudioDelta {
        /// Data to append
        delta: String,
        /// Position of the event in the stream
        #[serde(default, skip_serializing_if = "Option::is_none")]
        sequence_number: Option<u64>,
    }
}

reply! {
    /// The audio or its transcript is complete.
    AudioDone {
        /// Position of the event in the stream
        #[serde(default, skip_serializing_if = "Option::is_none")]
        sequence_number: Option<u64>,
    }
}

reply! {
    /// A shell command as it starts, or when it is complete.
    ShellCommand {
        /// Index of the output item
        output_index: u32,
        /// Index of the command in the call
        command_index: u32,
        /// The command
        command: String,
        /// Position of the event in the stream
        #[serde(default, skip_serializing_if = "Option::is_none")]
        sequence_number: Option<u64>,
    }
}

reply! {
    /// A fragment of a shell command.
    ShellCommandDelta {
        /// Index of the output item
        output_index: u32,
        /// Index of the command in the call
        command_index: u32,
        /// Text to append
        delta: String,
        /// Position of the event in the stream
        #[serde(default, skip_serializing_if = "Option::is_none")]
        sequence_number: Option<u64>,
    }
}

reply! {
    /// New text on a shell command's output streams.
    ShellOutputText {
        /// Text to append to the standard output
        #[serde(default, skip_serializing_if = "Option::is_none")]
        stdout: Option<String>,
        /// Text to append to the standard error output
        #[serde(default, skip_serializing_if = "Option::is_none")]
        stderr: Option<String>,
    }
}

reply! {
    /// A fragment of a shell command's output.
    ShellOutputDelta {
        /// ID of the output item
        item_id: String,
        /// Index of the output item
        output_index: u32,
        /// Index of the command in the call
        command_index: u32,
        /// Text to append
        delta: ShellOutputText,
        /// Position of the event in the stream
        #[serde(default, skip_serializing_if = "Option::is_none")]
        sequence_number: Option<u64>,
    }
}

/// How a shell command ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Ser, De)]
#[serde(tag = "type", rename_all = "snake_case")]
#[non_exhaustive]
pub enum ShellOutcome {
    /// The command ran too long
    Timeout,
    /// The command ended
    Exit {
        /// Exit code
        exit_code: i64,
    },
    /// An outcome this crate doesn't know. The event's payload holds it.
    #[serde(other)]
    Unknown,
}

reply! {
    /// The complete output of a shell command.
    ShellOutput {
        /// Standard output
        stdout: String,
        /// Standard error output
        stderr: String,
        /// How the command ended
        outcome: ShellOutcome,
    }
}

reply! {
    /// The output of a shell command is complete.
    ShellOutputDone {
        /// ID of the output item
        item_id: String,
        /// Index of the output item
        output_index: u32,
        /// Index of the command in the call
        command_index: u32,
        /// The outputs
        output: Vec<ShellOutput>,
        /// Position of the event in the stream
        #[serde(default, skip_serializing_if = "Option::is_none")]
        sequence_number: Option<u64>,
    }
}
