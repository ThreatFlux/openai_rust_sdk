use crate::error::{OpenAIError, Result};
use crate::models::functions::FunctionCall;
use serde_json::Value;
use std::collections::HashSet;

/// Helper struct for extracting tool call data with reduced complexity
#[derive(Debug)]
pub(crate) struct ToolCallExtractor<'a> {
    /// The tool call value to extract from
    call: &'a Value,
}

impl<'a> ToolCallExtractor<'a> {
    /// Create a new extractor for a tool call
    pub(crate) fn new(call: &'a Value) -> Self {
        Self { call }
    }

    /// Extract all required fields in a single operation
    pub(crate) fn extract_all(&self) -> Result<(&'a str, &'a str, &'a str)> {
        let id = self.extract_id()?;
        let function = self.extract_function()?;
        let name = self.extract_name(function)?;
        let arguments = self.extract_arguments(function)?;
        Ok((id, name, arguments))
    }

    /// Extract tool call ID
    fn extract_id(&self) -> Result<&'a str> {
        self.call
            .get("id")
            .and_then(Value::as_str)
            .filter(|id| !id.is_empty())
            .ok_or_else(|| OpenAIError::parsing("Tool call missing id"))
    }

    /// Extract function object
    fn extract_function(&self) -> Result<&'a Value> {
        self.call
            .get("function")
            .ok_or_else(|| OpenAIError::parsing("Tool call missing function"))
    }

    /// Extract function name
    fn extract_name(&self, function: &'a Value) -> Result<&'a str> {
        function
            .get("name")
            .and_then(Value::as_str)
            .filter(|name| !name.is_empty())
            .ok_or_else(|| OpenAIError::parsing("Function missing name"))
    }

    /// Extract function arguments
    fn extract_arguments(&self, function: &'a Value) -> Result<&'a str> {
        function
            .get("arguments")
            .and_then(|v| v.as_str())
            .ok_or_else(|| OpenAIError::parsing("Function missing arguments"))
    }
}

/// Parse a single tool call from the API response using structured extraction.
///
/// The arguments of a custom tool's call are its raw input text.
pub(crate) fn parse_single_tool_call(call: &Value) -> Result<FunctionCall> {
    let extractor = ToolCallExtractor::new(call);
    if let Some(custom) = call.get("custom").filter(|custom| !custom.is_null()) {
        let input = custom
            .get("input")
            .and_then(Value::as_str)
            .ok_or_else(|| OpenAIError::parsing("Custom tool call missing input"))?;
        let name = extractor.extract_name(custom)?;
        return Ok(FunctionCall::new(extractor.extract_id()?, name, input));
    }
    let (id, name, arguments) = extractor.extract_all()?;
    Ok(FunctionCall::new(id, name, arguments))
}

/// Read the calls in the message of a chat completion's choice.
///
/// Two calls with one ID are an error, since a result couldn't tell which it answers. So is a
/// choice that ends with calls but has none, or has something else than a list of them.
pub(crate) fn parse_tool_calls(choice: &Value) -> Result<Vec<FunctionCall>> {
    let calls = match &choice["message"]["tool_calls"] {
        Value::Null => &[],
        Value::Array(calls) => calls.as_slice(),
        _ => return Err(OpenAIError::parsing("the tool calls aren't a list")),
    };
    let calls = calls
        .iter()
        .map(parse_single_tool_call)
        .collect::<Result<Vec<_>>>()?;
    check_calls(&calls, choice["finish_reason"].as_str())?;
    Ok(calls)
}

/// Check that the calls of an answer have different IDs, and aren't missing
pub(crate) fn check_calls(calls: &[FunctionCall], finish_reason: Option<&str>) -> Result<()> {
    if calls.is_empty() && matches!(finish_reason, Some("tool_calls" | "function_call")) {
        return Err(OpenAIError::parsing(
            "the answer ends with tool calls but has none",
        ));
    }
    let mut ids = HashSet::new();
    if calls.iter().all(|call| ids.insert(&call.call_id)) {
        Ok(())
    } else {
        Err(OpenAIError::parsing("two tool calls have the same ID"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_call_with_an_empty_custom_field_is_a_function_call() {
        let call = json!({"id": "call_1", "type": "function", "custom": null,
            "function": {"name": "f", "arguments": "{}"}});
        assert_eq!(parse_single_tool_call(&call).unwrap().name, "f");
    }
}
