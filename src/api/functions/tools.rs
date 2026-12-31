use crate::error::{OpenAIError, Result};
use crate::models::functions::{FunctionCall, FunctionCallOutput, Grammar, Tool, ToolChoice};
use crate::schema::JsonSchema;
use serde_json::{Value, json};

use super::client::FunctionsApi;

impl FunctionsApi {
    /// Register a custom tool
    pub fn register_custom_tool(
        &mut self,
        tool: crate::models::functions::CustomTool,
    ) -> Result<()> {
        self.custom_tools.register_tool(tool)
    }

    /// Validate a call against the definition of its tool: the arguments of a function against
    /// its JSON schema, and the input of a custom tool against its grammar.
    ///
    /// # Errors
    ///
    /// Returns an error if the call doesn't fit, no tool has its name, or the schema or
    /// grammar can't be checked. Lark grammars can't.
    pub fn validate_function_call(&self, call: &FunctionCall, tools: &[Tool]) -> Result<()> {
        // Find the tool definition
        let tool = tools
            .iter()
            .find(|t| t.name() == call.name)
            .ok_or_else(|| OpenAIError::validation(format!("Unknown function: {}", call.name)))?;

        match tool {
            Tool::Function { function } => {
                // Parse arguments as JSON
                let args: Value = serde_json::from_str(&call.arguments)
                    .map_err(crate::validation_err!("Invalid JSON arguments: {}"))?;

                if !args.is_object() {
                    return Err(OpenAIError::validation(
                        "Function arguments must be a JSON object",
                    ));
                }
                JsonSchema::new(function.parameters.clone()).validate(&args)?;
            }
            Tool::Custom { custom_tool } => {
                if !self
                    .custom_tools
                    .validate_definition(custom_tool, &call.arguments)?
                {
                    return Err(OpenAIError::validation(format!(
                        "The input doesn't match the grammar of {}",
                        custom_tool.name
                    )));
                }
            }
        }
        Ok(())
    }

    /// Execute a function call (placeholder - actual execution is application-specific)
    pub async fn execute_function_call(&self, call: &FunctionCall) -> Result<FunctionCallOutput> {
        // Keep the public future lazy while adapting this local synchronous helper.
        std::future::ready(self.execute_function_call_sync(call)).await
    }

    /// Compute the legacy placeholder result without asynchronous I/O.
    fn execute_function_call_sync(&self, call: &FunctionCall) -> Result<FunctionCallOutput> {
        // This is a placeholder implementation
        // In practice, applications would provide their own function executors

        match call.name.as_str() {
            "get_weather" => {
                let args: Value = call.arguments_json()?;
                let location = args
                    .get("location")
                    .and_then(|v| v.as_str())
                    .unwrap_or("unknown");

                let result = json!({
                    "location": location,
                    "temperature": 22,
                    "unit": "celsius",
                    "description": "Sunny"
                });

                Ok(FunctionCallOutput::from_json(&call.call_id, &result)
                    .map_err(OpenAIError::Json)?)
            }
            "get_time" => {
                let result = json!({
                    "current_time": crate::Timestamp::now().to_string(),
                    "timezone": "UTC"
                });

                Ok(FunctionCallOutput::from_json(&call.call_id, &result)
                    .map_err(OpenAIError::Json)?)
            }
            _ => Err(OpenAIError::invalid_request(format!(
                "Unknown function: {}",
                call.name
            ))),
        }
    }
}

/// The Chat Completions form of a tool
pub(crate) fn chat_tool(tool: &Tool) -> Result<Value> {
    Ok(match tool {
        Tool::Function { function } => json!({"type": "function", "function": {
            "name": function.name,
            "description": function.description,
            "parameters": function.parameters,
            "strict": function.strict,
        }}),
        Tool::Custom { custom_tool } => {
            let mut custom =
                json!({"name": custom_tool.name, "description": custom_tool.description});
            match &custom_tool.grammar {
                None => {}
                Some(Grammar::Lark { definition }) => {
                    custom["format"] = chat_grammar("lark", definition);
                }
                Some(Grammar::Regex { pattern, flags }) => {
                    if flags.as_ref().is_some_and(|flags| !flags.is_empty()) {
                        return Err(OpenAIError::invalid_request(
                            "the API takes no separate regex flags; put them in the pattern",
                        ));
                    }
                    custom["format"] = chat_grammar("regex", pattern);
                }
            }
            json!({"type": "custom", "custom": custom})
        }
    })
}

/// The Chat Completions form of a custom tool's grammar
fn chat_grammar(syntax: &str, definition: &str) -> Value {
    json!({"type": "grammar", "grammar": {"syntax": syntax, "definition": definition}})
}

/// The Chat Completions form of a tool choice, which names the kind of each tool
pub(crate) fn chat_tool_choice(choice: &ToolChoice, tools: &[Tool]) -> Value {
    let reference = |name: &str| {
        let is_custom =
            |tool: &Tool| matches!(tool, Tool::Custom { custom_tool } if custom_tool.name == name);
        if tools.iter().any(is_custom) {
            json!({"type": "custom", "custom": {"name": name}})
        } else {
            json!({"type": "function", "function": {"name": name}})
        }
    };
    match choice {
        ToolChoice::Function(selection) => reference(&selection.name),
        ToolChoice::AllowedTools(selection) => {
            let names = selection.allowed_tools.iter();
            let tools: Vec<_> = names.map(|name| reference(name)).collect();
            json!({"type": "allowed_tools", "allowed_tools": {"mode": "auto", "tools": tools}})
        }
        simple => json!(simple),
    }
}
