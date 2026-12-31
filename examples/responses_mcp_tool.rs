//! Example: Responses API with MCP tool integration.
//!
//! This sample demonstrates how to call the Responses API with an enhanced MCP tool.
//! It streams events so you can observe when the model triggers the MCP server and
//! then prints the final assistant reply.
//!
//! Required environment variables:
//! - `OPENAI_API_KEY`
//!
//! Optional environment variables:
//! - `MCP_SERVER_URL` (defaults to `http://localhost:8989`) pointing at a running MCP server
//! - `MCP_SERVER_LABEL` (defaults to `docs_mcp`)
//! - `MCP_BEARER_TOKEN` for authenticated MCP servers.

use std::env;
use std::io::{self, Write};

use anyhow::{Context, bail};
use futures::StreamExt;
use openai_rust_sdk::{
    api::responses_v2::ResponsesEventStream,
    client::OpenAIClient,
    models::{
        responses::message_types::{Message, MessageContentInput, MessageRole},
        responses_v2::{CreateResponseRequest, ResponseStreamEvent},
        tools::{EnhancedToolChoice, McpApproval, ToolBuilder},
    },
};
use serde_json::to_string_pretty;

const DEFAULT_MCP_URL: &str = "http://localhost:8989";

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let api_key =
        env::var("OPENAI_API_KEY").context("Set the OPENAI_API_KEY environment variable")?;
    let (mcp_url, used_default_server) = match env::var("MCP_SERVER_URL") {
        Ok(url) if !url.trim().is_empty() => (url, false),
        Ok(_) | Err(env::VarError::NotPresent) => (DEFAULT_MCP_URL.to_string(), true),
        Err(env::VarError::NotUnicode(_)) => {
            bail!("MCP_SERVER_URL contains non-Unicode data; please set a valid URL")
        }
    };
    let mcp_label = env::var("MCP_SERVER_LABEL").unwrap_or_else(|_| "docs_mcp".to_string());
    let mcp_token = env::var("MCP_BEARER_TOKEN").ok();

    let mut plan_steps = vec![if used_default_server {
        format!("Use default MCP server at {DEFAULT_MCP_URL} because MCP_SERVER_URL is not set.")
    } else {
        format!("Use MCP server configured via MCP_SERVER_URL: {mcp_url}")
    }];
    plan_steps.push(format!(
        "Confirm the MCP server is running and reachable at {mcp_url}."
    ));
    plan_steps.push(
        "Run `cargo run --example responses_mcp_tool` to stream tool call events.".to_string(),
    );
    plan_steps.push(
        "Watch for `mcp_call` items to verify the MCP server handled the documentation lookup."
            .to_string(),
    );
    plan_steps.push("Review the assistant summary for the final response.".to_string());

    println!("Test plan for MCP server integration:");
    for (idx, step) in plan_steps.iter().enumerate() {
        println!("  {}. {}", idx + 1, step);
    }
    println!();

    // With `Always`, the response ends at an `mcp_approval_request` item, and the call runs only
    // after a further request with an `mcp_approval_response`. Trust the server before you use
    // `Never`.
    let mut builder = ToolBuilder::mcp(&mcp_label, &mcp_url).require_approval(McpApproval::Never);

    if let Some(token) = mcp_token {
        builder = builder.header("Authorization", format!("Bearer {token}"));
    }

    let mcp_tool = builder.build();

    let developer = Message {
        role: MessageRole::Developer,
        content: MessageContentInput::Text(format!(
            "You can query the {mcp_label} MCP server for project documentation or task helpers. \
             Prefer MCP tool calls when the user asks for specific procedures or references."
        )),
    };

    let user = Message::user(
        "Using the docs MCP server, find the `make watch-run` workflow and summarize the steps.",
    );

    let request = CreateResponseRequest::new_messages("gpt-5.6-sol", vec![developer, user])
        .with_enhanced_tools(vec![mcp_tool])
        .with_enhanced_tool_choice(EnhancedToolChoice::Auto)
        .with_parallel_tool_calls(false)
        .with_streaming(true);

    let client = OpenAIClient::new(api_key)?;
    let stream = client.stream_response_v2(&request).await?;

    println!("Streaming response with MCP tool events:\n");

    let assistant_text = print_events(stream).await?;
    if assistant_text.is_empty() {
        println!("\nThe assistant gave no summary.");
    } else {
        println!("\nAssistant summary:\n{assistant_text}");
    }

    Ok(())
}

/// Print the events of a stream and return the text of the answer.
///
/// An answer that failed or was cut off is an error.
async fn print_events(mut stream: ResponsesEventStream) -> anyhow::Result<String> {
    let mut assistant_text = String::new();

    while let Some(event) = stream.next().await {
        match event? {
            ResponseStreamEvent::OutputItemAdded { item, .. } => {
                println!("→ Output item: {}", item.item_type);
            }
            // The arguments and the output are complete only now.
            ResponseStreamEvent::OutputItemDone { item, .. } if item.item_type == "mcp_call" => {
                println!("  MCP call payload:\n{}", to_string_pretty(&item)?);
            }
            ResponseStreamEvent::OutputTextDelta { delta, .. } => {
                print!("{delta}");
                assistant_text.push_str(&delta);
                io::stdout().flush().ok();
            }
            ResponseStreamEvent::OutputTextDone { text, .. } => {
                assistant_text = text;
                println!("\n");
            }
            ResponseStreamEvent::ResponseCompleted { response, .. } => {
                println!("\nFinal status: {:?}", response.status);
                if let Some(usage) = response.usage {
                    println!(
                        "Token usage => input: {}, output: {}, total: {}",
                        usage.input_tokens, usage.output_tokens, usage.total_tokens
                    );
                }
                return Ok(assistant_text);
            }
            event => {
                if let Some(problem) = problem(event) {
                    println!();
                    bail!(problem);
                }
            }
        }
    }
    bail!("the stream ended before the answer did")
}

/// Why an event means that there is no complete answer
fn problem(event: ResponseStreamEvent) -> Option<String> {
    let text = match event {
        ResponseStreamEvent::RefusalDone { refusal, .. } => format!("the model refused: {refusal}"),
        ResponseStreamEvent::ResponseIncomplete { response, .. } => {
            let reason = response.incomplete_reason();
            let reason = reason
                .as_ref()
                .map_or("unknown reason", |reason| reason.as_str());
            format!("the answer was cut off: {reason}")
        }
        ResponseStreamEvent::ResponseFailed { response, .. } => {
            let message = response.error.and_then(|error| error.message);
            format!("the response failed: {}", message.unwrap_or_default())
        }
        ResponseStreamEvent::StreamError { error, .. } => {
            format!("stream error: {}", error.message.unwrap_or_default())
        }
        _ => return None,
    };
    Some(text)
}
