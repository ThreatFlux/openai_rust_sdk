//! Turns the chunks of a streamed chat completion into function events

use crate::error::{OpenAIError, Result};
use crate::models::functions::FunctionCall;
use crate::models::responses::{
    ResponseChoice, ResponseOutput, ResponseResult, StreamChoice, StreamChunk,
};
use std::collections::BTreeMap;

use super::types::{FunctionCallBuilder, FunctionStreamEvent};

/// What a stream has said so far
#[derive(Default)]
pub(crate) struct FunctionStreamState {
    /// Text of the answer
    content: String,
    /// Text of a refusal
    refusal: String,
    /// Calls by their index in the reply
    calls: BTreeMap<u32, FunctionCallBuilder>,
    /// Whether the answer is complete
    finished: bool,
}

impl FunctionStreamState {
    /// Whether the answer is complete
    pub const fn is_finished(&self) -> bool {
        self.finished
    }

    /// Read a chunk, which gives any number of events
    pub fn process_chunk(&mut self, chunk: &StreamChunk) -> Result<Vec<FunctionStreamEvent>> {
        let mut events = Vec::new();
        for choice in &chunk.choices {
            self.read_delta(choice, &mut events);
            if let Some(reason) = &choice.finish_reason {
                self.finished = true;
                self.finish(chunk, choice.index, reason, &mut events)?;
                break;
            }
        }
        Ok(events)
    }

    /// Add what a chunk brings
    fn read_delta(&mut self, choice: &StreamChoice, events: &mut Vec<FunctionStreamEvent>) {
        if let Some(content) = &choice.delta.content {
            self.content.push_str(content);
            events.push(FunctionStreamEvent::ContentDelta {
                content: content.clone(),
            });
        }
        if let Some(refusal) = &choice.delta.refusal {
            self.refusal.push_str(refusal);
        }
        for delta in choice.delta.tool_calls.iter().flatten() {
            let builder = self.calls.entry(delta.index).or_default();
            if let Some(id) = &delta.id {
                builder.call_id = Some(id.clone());
            }
            if let Some(function) = &delta.function {
                let (name, arguments) = (&function.name, &function.arguments);
                read_call(builder, name.as_deref(), arguments.as_deref(), events);
            }
            if let Some(custom) = &delta.custom {
                let (name, input) = (&custom.name, &custom.input);
                read_call(builder, name.as_deref(), input.as_deref(), events);
            }
        }
    }

    /// End the answer
    fn finish(
        &mut self,
        chunk: &StreamChunk,
        index: u32,
        reason: &str,
        events: &mut Vec<FunctionStreamEvent>,
    ) -> Result<()> {
        let builders = std::mem::take(&mut self.calls).into_values();
        let calls = builders
            .map(FunctionCallBuilder::build)
            .collect::<Option<Vec<FunctionCall>>>()
            .ok_or_else(|| OpenAIError::streaming("a streamed tool call has no ID or name"))?;
        // The last call of an answer that was stopped may be cut off. The response holds it.
        if !matches!(reason, "length" | "content_filter") {
            events.extend(
                calls
                    .iter()
                    .cloned()
                    .map(|call| FunctionStreamEvent::FunctionCallCompleted { call }),
            );
        }
        let text = |text: &mut String| Some(std::mem::take(text)).filter(|text| !text.is_empty());
        events.push(FunctionStreamEvent::Completed {
            response: ResponseResult {
                id: Some(chunk.id.clone()),
                object: chunk.object.clone(),
                created: chunk.created,
                model: chunk.model.clone(),
                choices: vec![ResponseChoice {
                    index,
                    message: ResponseOutput {
                        content: text(&mut self.content),
                        refusal: text(&mut self.refusal),
                        tool_calls: None,
                        function_calls: (!calls.is_empty()).then_some(calls),
                        structured_data: None,
                        schema_validation: None,
                    },
                    finish_reason: Some(reason.to_string()),
                }],
                // The stream doesn't report it unless asked to.
                usage: None,
            },
        });
        Ok(())
    }
}

/// Add a piece of a call: a function's JSON arguments, or the raw input of a custom tool
fn read_call(
    builder: &mut FunctionCallBuilder,
    name: Option<&str>,
    arguments: Option<&str>,
    events: &mut Vec<FunctionStreamEvent>,
) {
    if let Some(name) = name {
        builder.name = Some(name.to_string());
        if let Some(call_id) = &builder.call_id {
            events.push(FunctionStreamEvent::FunctionCallStarted {
                call_id: call_id.clone(),
                function_name: name.to_string(),
            });
        }
    }
    if let Some(arguments) = arguments {
        builder.arguments.push_str(arguments);
        if let Some(call_id) = &builder.call_id {
            events.push(FunctionStreamEvent::FunctionCallArgumentsDelta {
                call_id: call_id.clone(),
                arguments_delta: arguments.to_string(),
            });
        }
    }
}
