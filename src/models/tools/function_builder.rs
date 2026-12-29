//! Builder for function tools

use super::{AllowedToolCaller, FunctionTool};
use crate::models::wire::tool_builder;
use serde_json::Value;

tool_builder! {
    /// Builder for function tools
    FunctionBuilder: FunctionTool => Function {
        value {
            strict: bool,
            output_schema: Value,
            defer_loading: bool,
            allowed_callers: Vec<AllowedToolCaller>,
        }
    }
}

impl FunctionBuilder {
    /// Start a function that takes no arguments
    #[must_use]
    pub fn new(name: impl Into<String>, description: impl Into<String>) -> Self {
        let parameters = serde_json::json!({
            "type": "object",
            "properties": {},
            "required": []
        });
        Self {
            config: FunctionTool::new(name, description, parameters),
        }
    }

    /// Set the JSON schema of the arguments
    #[must_use]
    pub fn parameters(mut self, params: Value) -> Self {
        self.config.parameters = params;
        self
    }

    /// Set whether the model may go on before it gets the output
    #[must_use]
    pub fn asynchronous(mut self, value: bool) -> Self {
        self.config.is_async = Some(value);
        self
    }
}
