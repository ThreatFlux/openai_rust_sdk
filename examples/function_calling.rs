#![allow(clippy::pedantic, clippy::nursery)]
//! Comprehensive examples of function calling with the `OpenAI` SDK
//!
//! This example demonstrates:
//! - Basic function calling (`get_weather` example)
//! - Multiple function calls in parallel
//! - Custom tools with grammar
//! - Streaming function calls
//! - Complete conversation flow with function results

use futures::StreamExt;
use openai_rust_sdk::{
    ChatBuilder, Message, OpenAIClient,
    api::functions::{FunctionConfig, FunctionResponseResult},
    api::streaming::FunctionStreamEvent,
    builders::FunctionBuilder,
    models::functions::{CustomTool, FunctionCall, FunctionCallOutput, Tool, ToolChoice},
    models::responses::ResponseResult,
};
use serde_json::json;
use std::io::Write;

mod common;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Initialize the client
    let client = OpenAIClient::new(common::try_get_api_key()?)?;

    println!("=== OpenAI Function Calling Examples ===\n");

    // Example 1: Basic function calling
    basic_function_calling(&client).await?;

    // Example 2: Multiple functions in parallel
    parallel_function_calling(&client).await?;

    // Example 3: Custom tools with grammar
    custom_tools_example(&client).await?;

    // Example 4: Streaming function calls
    streaming_function_calls(&client).await?;

    // Example 5: Complete conversation flow
    complete_conversation_flow(&client).await?;

    // Example 6: Weather assistant
    weather_assistant_example(&client).await?;

    Ok(common::finish()?)
}

/// Runs a function that the model called. Replace this with your own functions.
fn run_function(call: &FunctionCall) -> FunctionCallOutput {
    let result = match call.name.as_str() {
        "get_weather" | "get_current_weather" => json!({"temperature": 22, "unit": "celsius"}),
        "get_weather_forecast" => json!([{"day": 1, "temperature": 21, "rain": false}]),
        "get_weather_alerts" => json!([]),
        "get_time" => json!({"time": "2026-12-29T09:00:00-05:00"}),
        "search_events" => json!([{"name": "Jazz in the park", "time": "18:00"}]),
        // Tell the model what went wrong, so that it can go on without the function.
        name => json!({"error": format!("unknown function {name}")}),
    };
    FunctionCallOutput::new(&call.call_id, result.to_string())
}

/// Print a reply, and count it once if it isn't whole. A reply with only calls has no text.
fn print_reply(label: &str, response: &FunctionResponseResult) {
    let answer = common::function_answer(response);
    if response.content.is_some()
        || response.refusal.is_some()
        || response.function_calls.is_empty()
    {
        println!("{label}: {answer}");
    }
}

/// Print the answer to the function results
fn print_final(label: &str, response: &FunctionResponseResult) {
    println!("{label}: {}", common::function_answer(response));
    let is_whole = !response.is_incomplete() && response.refusal.is_none();
    // `function_answer` has counted a reply that isn't whole.
    if is_whole && !response.function_calls.is_empty() {
        let calls = response.function_calls.len();
        common::print_problem(format_args!(
            "⚠️ The model asked for {calls} more calls, which aren't run."
        ));
    }
}

/// Example 1: Basic function calling with get_weather
async fn basic_function_calling(client: &OpenAIClient) -> Result<(), Box<dyn std::error::Error>> {
    println!("1. Basic Function Calling - Weather Information");
    println!("================================================");

    // Create a weather function
    let weather_function = FunctionBuilder::weather_function(
        "get_weather",
        "Get current weather information for a location",
    )
    .build()?;

    let tools = vec![Tool::function(weather_function)];

    // Make a simple function call
    let response = client
        .call_function(
            "gpt-6.2-sol",
            "What's the weather like in San Francisco?",
            tools,
            Some(ToolChoice::auto()),
        )
        .await?;

    println!("Response content: {}", common::function_answer(&response));
    println!("Function calls made: {}", response.function_calls.len());

    if response.is_incomplete() {
        println!("The answer was cut off, so its calls aren't run.\n");
        return Ok(());
    }

    for call in &response.function_calls {
        println!("- Function: {} (ID: {})", call.name, call.call_id);
        println!("  Arguments: {}", call.arguments);

        // Execute the function call
        let result = run_function(call);
        println!("  Result: {}", result.output);
    }

    println!();
    Ok(())
}

/// Example 2: Multiple functions in parallel
async fn parallel_function_calling(
    client: &OpenAIClient,
) -> Result<(), Box<dyn std::error::Error>> {
    println!("2. Parallel Function Calling");
    println!("============================");

    let tools = create_parallel_function_tools()?;
    let config = create_parallel_function_config(tools);
    let request = create_parallel_function_request();

    execute_parallel_function_flow(client, &request, &config).await?;

    println!();
    Ok(())
}

/// Create tools for parallel function calling
fn create_parallel_function_tools() -> Result<Vec<Tool>, Box<dyn std::error::Error>> {
    let weather_function =
        FunctionBuilder::weather_function("get_weather", "Get weather information for a location")
            .build()?;

    let time_function = FunctionBuilder::new()
        .name("get_time")
        .description("Get current time for a timezone")
        .optional_string("timezone", "Timezone (e.g., 'America/New_York')")
        .build()?;

    let search_function =
        FunctionBuilder::search_function("search_events", "Search for local events in a city")
            .build()?;

    Ok(vec![
        Tool::function(weather_function),
        Tool::function(time_function),
        Tool::function(search_function),
    ])
}

/// Create function config for parallel calls
fn create_parallel_function_config(tools: Vec<Tool>) -> FunctionConfig {
    FunctionConfig::new()
        .with_tools(tools)
        .with_parallel_calls(true)
}

/// Create request for parallel function demo
fn create_parallel_function_request() -> openai_rust_sdk::models::responses::ResponseRequest {
    let conversation = ChatBuilder::new()
        .user("I'm visiting New York tomorrow. Can you tell me the weather, current time, and any interesting events happening?");

    openai_rust_sdk::models::responses::ResponseRequest::new_messages(
        "gpt-6.2-sol",
        conversation.build(),
    )
}

/// Execute the parallel function calling flow
async fn execute_parallel_function_flow(
    client: &OpenAIClient,
    request: &openai_rust_sdk::models::responses::ResponseRequest,
    config: &FunctionConfig,
) -> Result<(), Box<dyn std::error::Error>> {
    let response = client.create_function_response(request, config).await?;

    println!("Response: {}", common::function_answer(&response));
    println!("Function calls: {}", response.function_calls.len());

    if response.is_incomplete() {
        println!("The answer was cut off, so its calls aren't run.");
        return Ok(());
    }

    // Execute all function calls
    let mut results = Vec::new();
    for call in &response.function_calls {
        println!("Executing: {} with args: {}", call.name, call.arguments);
        results.push(run_function(call));
    }

    // Submit results and get final response
    if !results.is_empty() {
        let final_response = client
            .submit_function_results(results, request, config)
            .await?;
        print_final("Final response", &final_response);
    }

    Ok(())
}

/// Example 3: Custom tools with grammar
async fn custom_tools_example(_client: &OpenAIClient) -> Result<(), Box<dyn std::error::Error>> {
    println!("3. Custom Tools with Grammar");
    println!("============================");

    // Create a custom tool with Lark grammar
    let parser_tool = CustomTool::new(
        "parse_query",
        "Parse natural language queries into structured data",
    )
    .with_lark_grammar(
        r#"
        start: command
        command: action target*
        action: "find" | "search" | "get" | "show"
        target: location | time | person
        location: "in" WORD+
        time: "at" TIME | "on" DATE
        person: "for" WORD+
        
        TIME: /\d{1,2}:\d{2}/
        DATE: /\d{4}-\d{2}-\d{2}/
        WORD: /\w+/
        
        %ignore " "
    "#,
    );

    // Create a regex-based tool
    let email_extractor = CustomTool::new("extract_emails", "Extract email addresses from text")
        // The API takes no separate regex flags.
        .with_regex_grammar(r"[a-zA-Z0-9._%+-]+@[a-zA-Z0-9.-]+\.[a-zA-Z]{2,}", None);

    println!("Created custom tools:");
    println!("- Parser tool: {}", parser_tool.name);
    println!("- Email extractor: {}", email_extractor.name);

    // In a real application, you would register these with the client
    // and use them in function calling workflows

    println!();
    Ok(())
}

/// Example 4: Streaming function calls
async fn streaming_function_calls(client: &OpenAIClient) -> Result<(), Box<dyn std::error::Error>> {
    println!("4. Streaming Function Calls");
    println!("===========================");

    let tools = vec![Tool::function(
        FunctionBuilder::weather_function("get_weather", "Get weather information").build()?,
    )];

    // Create a streaming function call
    let mut stream = client
        .streaming()
        .call_function_stream(
            "gpt-6.2-sol",
            "What's the weather in Tokyo and London?",
            tools,
            Some(ToolChoice::auto()),
        )
        .await?;

    println!("Streaming function calls...");
    let mut ended = false;
    while let Some(event) = stream.next().await {
        ended = print_stream_event(event.inspect_err(|_| println!())?);
        if ended {
            break;
        }
    }
    if !ended {
        common::print_problem("\n⚠️ The stream ended before the answer did.");
    }

    println!();
    Ok(())
}

/// Show an event of the stream and run a call that is complete. Returns whether the stream ended.
fn print_stream_event(event: FunctionStreamEvent) -> bool {
    match event {
        FunctionStreamEvent::ContentDelta { content } => {
            print!("{content}");
            std::io::stdout().flush().ok();
        }
        FunctionStreamEvent::FunctionCallStarted {
            call_id,
            function_name,
        } => println!("\n🔧 Function call started: {function_name} ({call_id})"),
        FunctionStreamEvent::FunctionCallArgumentsDelta {
            call_id,
            arguments_delta,
        } => {
            print!("Args[{call_id}]: {arguments_delta}");
            std::io::stdout().flush().ok();
        }
        FunctionStreamEvent::FunctionCallCompleted { call } => {
            println!("\n✅ Function call completed: {}", call.name);
            println!("   Final arguments: {}", call.arguments);
            let result = run_function(&call);
            println!("   Result: {}", result.output);
        }
        FunctionStreamEvent::Completed { response } => {
            println!("\n{}", stream_ending(&response));
            return true;
        }
        FunctionStreamEvent::Error { message } => {
            common::print_problem(format_args!("\n❌ Error: {message}"));
            return true;
        }
    }
    false
}

/// How a stream ended: with the whole answer, or early
fn stream_ending(response: &ResponseResult) -> String {
    let reason = response
        .choices
        .first()
        .and_then(|choice| choice.finish_reason.as_deref());
    if response.is_incomplete() {
        common::count_problem();
        let reason = reason.unwrap_or("unknown reason");
        format!("⚠️ The answer ended early ({reason}), so its last call isn't run.")
    } else if !common::is_whole(response) {
        format!(
            "⚠️ The model didn't answer: {}",
            common::checked_answer(response)
        )
    } else {
        "🏁 Stream completed".to_string()
    }
}

/// Example 5: Complete conversation flow with multiple rounds
async fn complete_conversation_flow(
    client: &OpenAIClient,
) -> Result<(), Box<dyn std::error::Error>> {
    println!("5. Complete Conversation Flow");
    println!("=============================");

    let tools = create_conversation_tools()?;
    let initial_messages = create_initial_conversation();
    let conversation_results = execute_conversation_flow(client, tools, initial_messages).await?;
    display_conversation_results(&conversation_results);

    println!();
    Ok(())
}

/// `function_conversation` runs only the built-in demo functions `get_weather` and `get_time`.
fn create_conversation_tools() -> Result<Vec<Tool>, Box<dyn std::error::Error>> {
    let weather_function =
        FunctionBuilder::weather_function("get_weather", "Get weather information").build()?;

    let time_function = FunctionBuilder::new()
        .name("get_time")
        .description("Get the current time in UTC")
        .build()?;

    Ok(vec![
        Tool::function(weather_function),
        Tool::function(time_function),
    ])
}

fn create_initial_conversation() -> Vec<Message> {
    let message = "Compare the weather in Oslo and Rome, and tell me what time it is now.";
    println!("User: {message}");
    vec![Message::user(message)]
}

async fn execute_conversation_flow(
    client: &OpenAIClient,
    tools: Vec<Tool>,
    initial_messages: Vec<Message>,
) -> Result<Vec<FunctionResponseResult>, Box<dyn std::error::Error>> {
    client
        .function_conversation(
            "gpt-6.2-sol",
            initial_messages,
            tools,
            Some(5), // Max 5 iterations
        )
        .await
        .map_err(|e| e.into())
}

fn display_conversation_results(conversation_results: &[FunctionResponseResult]) {
    for (i, result) in conversation_results.iter().enumerate() {
        println!("\n--- Round {} ---", i + 1);

        print_reply("Assistant", result);

        if !result.function_calls.is_empty() {
            println!("Function calls made: {}", result.function_calls.len());
            for call in &result.function_calls {
                println!("  - {}: {}", call.name, call.arguments);
            }
        }

        if result.is_incomplete() {
            println!("The answer was cut off, so its calls weren't run.");
        } else if i + 1 == conversation_results.len()
            && result.refusal.is_none()
            && !result.function_calls.is_empty()
        {
            common::print_problem("⚠️ The conversation ended before the final answer.");
        }
    }
}

/// Example 6: Weather assistant with error handling
async fn weather_assistant_example(
    client: &OpenAIClient,
) -> Result<(), Box<dyn std::error::Error>> {
    print_weather_assistant_header();

    let tools = create_weather_tools()?;
    let conversation = create_weather_conversation();
    let config = create_weather_function_config(tools);
    let request = create_weather_request(conversation);

    execute_weather_assistant_flow(client, &request, &config).await?;

    println!();
    Ok(())
}

fn print_weather_assistant_header() {
    println!("6. Weather Assistant with Error Handling");
    println!("=======================================");
}

fn create_weather_tools() -> Result<Vec<Tool>, Box<dyn std::error::Error>> {
    let current_weather = FunctionBuilder::weather_function(
        "get_current_weather",
        "Get current weather for a location",
    )
    .build()?;

    let weather_forecast = FunctionBuilder::new()
        .name("get_weather_forecast")
        .description("Get weather forecast for multiple days")
        .required_string("location", "Location to get forecast for")
        .required_integer("days", "Number of days (1-7)")
        .build()?;

    let weather_alerts = FunctionBuilder::new()
        .name("get_weather_alerts")
        .description("Get weather alerts and warnings")
        .required_string("location", "Location to check for alerts")
        .build()?;

    Ok(vec![
        Tool::function(current_weather),
        Tool::function(weather_forecast),
        Tool::function(weather_alerts),
    ])
}

fn create_weather_conversation() -> ChatBuilder {
    let conversation = ChatBuilder::new()
        .developer("You are a helpful weather assistant. Use the available functions to provide accurate weather information. Always check for weather alerts when appropriate.")
        .user("I'm planning a camping trip to Yellowstone National Park next weekend. What should I expect weather-wise?");

    println!(
        "User: I'm planning a camping trip to Yellowstone National Park next weekend. What should I expect weather-wise?"
    );

    conversation
}

fn create_weather_function_config(tools: Vec<Tool>) -> FunctionConfig {
    FunctionConfig::new()
        .with_tools(tools)
        .with_tool_choice(ToolChoice::auto())
        .with_parallel_calls(true)
}

fn create_weather_request(
    conversation: ChatBuilder,
) -> openai_rust_sdk::models::responses::ResponseRequest {
    openai_rust_sdk::models::responses::ResponseRequest::new_messages(
        "gpt-6.2-sol",
        conversation.build(),
    )
}

async fn execute_weather_assistant_flow(
    client: &OpenAIClient,
    request: &openai_rust_sdk::models::responses::ResponseRequest,
    config: &FunctionConfig,
) -> Result<(), Box<dyn std::error::Error>> {
    match client.create_function_response(request, config).await {
        Ok(response) => {
            handle_weather_response(client, response, request, config).await?;
        }
        Err(e) => {
            common::print_problem(format_args!("❌ Error in function calling: {e}"));
        }
    }
    Ok(())
}

async fn handle_weather_response(
    client: &OpenAIClient,
    response: FunctionResponseResult,
    request: &openai_rust_sdk::models::responses::ResponseRequest,
    config: &FunctionConfig,
) -> Result<(), Box<dyn std::error::Error>> {
    print_reply("Assistant", &response);

    if response.is_incomplete() {
        println!("⚠️ The answer was cut off, so its calls aren't run.");
        return Ok(());
    }

    let all_results = execute_weather_function_calls(&response.function_calls);

    if !all_results.is_empty() {
        submit_weather_function_results(client, all_results, request, config).await;
    }

    Ok(())
}

fn execute_weather_function_calls(function_calls: &[FunctionCall]) -> Vec<FunctionCallOutput> {
    let mut all_results = Vec::new();
    for call in function_calls {
        let result = run_function(call);
        println!("✅ {}: {}", call.name, result.output);
        all_results.push(result);
    }
    all_results
}

async fn submit_weather_function_results(
    client: &OpenAIClient,
    all_results: Vec<FunctionCallOutput>,
    request: &openai_rust_sdk::models::responses::ResponseRequest,
    config: &FunctionConfig,
) {
    match client
        .submit_function_results(all_results, request, config)
        .await
    {
        Ok(final_response) => {
            print_final("Assistant (final)", &final_response);
        }
        Err(e) => {
            common::print_problem(format_args!("❌ Error getting final response: {e}"));
        }
    }
}

/// Helper function to demonstrate function result formats
fn _demo_function_results() {
    println!("Demo: Different function result formats");

    // JSON result
    let json_result = FunctionCallOutput::from_json(
        "call-123",
        &json!({
            "temperature": 22.5,
            "humidity": 65,
            "description": "Partly cloudy",
            "wind": {
                "speed": 10,
                "direction": "NW"
            }
        }),
    )
    .unwrap();

    println!("JSON result: {}", json_result.output);

    // Simple string result
    let string_result = FunctionCallOutput::new(
        "call-456",
        "The meeting has been scheduled for 2:00 PM tomorrow.",
    );

    println!("String result: {}", string_result.output);

    // Error result
    let error_result = FunctionCallOutput::new(
        "call-789",
        "Error: Location not found. Please check the spelling and try again.",
    );

    println!("Error result: {}", error_result.output);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A reply with one call and no text, which ended for this reason
    fn reply(finish_reason: &str) -> FunctionResponseResult {
        FunctionResponseResult {
            content: None,
            refusal: None,
            function_calls: vec![FunctionCall {
                call_id: "call_1".to_string(),
                name: "get_time".to_string(),
                arguments: "{}".to_string(),
            }],
            response: json!({"choices": [{"finish_reason": finish_reason}]}),
        }
    }

    #[test]
    fn a_reply_that_is_not_whole_counts_once() {
        let _lock = common::PROBLEMS_LOCK.blocking_lock();
        let whole = || reply("tool_calls");
        let cut_off = || reply("length");
        let counted = |print: &dyn Fn()| {
            let before = common::problems();
            print();
            common::problems() - before
        };
        assert_eq!(counted(&|| print_reply("Test", &whole())), 0);
        assert_eq!(counted(&|| print_reply("Test", &cut_off())), 1);
        // Calls after the last round are a problem of their own, but not one more.
        assert_eq!(counted(&|| print_final("Test", &whole())), 1);
        assert_eq!(counted(&|| print_final("Test", &cut_off())), 1);
        let rounds = [whole(), cut_off()];
        assert_eq!(counted(&|| display_conversation_results(&rounds)), 1);
        assert_eq!(counted(&|| display_conversation_results(&rounds[..1])), 1);
    }
}
