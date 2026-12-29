//! Function tool settings

use super::AllowedToolCaller;
use crate::models::wire::tool_config;
use serde_json::Value;

tool_config! {
    /// A function that the model can call
    FunctionTool {
        required {
            /// Name of the function
            name: String,
            /// What the function does
            description: String,
            /// JSON schema of the arguments
            parameters: Value,
        }
        value {
            /// Whether arguments must match the schema exactly
            strict: bool => with_strict,
            /// Whether the model may go on before it gets the output
            #[serde(rename = "async")]
            is_async: bool => with_async,
            /// JSON schema of the output
            output_schema: Value => with_output_schema,
            /// Whether the function is loaded through tool search
            defer_loading: bool => with_defer_loading,
            /// Who may call the function
            allowed_callers: Vec<AllowedToolCaller> => with_allowed_callers,
        }
    }
}
