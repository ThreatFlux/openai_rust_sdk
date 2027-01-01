#![allow(clippy::pedantic, clippy::nursery)]
//! # Enhanced Tools Demo
//!
//! This example demonstrates how to use the comprehensive tools support including:
//! - Web Search: Include internet data in responses
//! - File Search: Search uploaded files for context
//! - Remote MCP: Access Model Context Protocol servers
//! - Function Calling: Call custom functions
//! - Image Generation: Generate or edit images
//! - Code Interpreter: Execute code in secure containers
//!
//! Usage:
//! ```bash
//! export OPENAI_API_KEY=your_api_key_here
//! # Optional, for the two steps that search your files
//! export VECTOR_STORE_ID=the_id_of_one_of_your_vector_stores
//! cargo run --example enhanced_tools_demo
//! ```

use openai_rust_sdk::{
    Result as ApiResult,
    client::OpenAIClient,
    models::{
        responses::{ResponseRequest, ResponseResult},
        responses_v2::{CreateResponseRequest, ResponseItem, ResponseObject},
        tools::{McpApproval, ToolBuilder, WebSearchContextSize},
    },
};

mod common;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let api = setup_api()?;

    println!("🛠️ Enhanced Tools Demo");
    println!("======================");

    run_all_demos(&api).await;
    print_summary();

    Ok(common::finish()?)
}

async fn run_all_demos(api: &OpenAIClient) {
    // Use macro to reduce cyclomatic complexity by eliminating branching
    macro_rules! run_demos {
        ($($demo_fn:ident),*) => {
            $(
                $demo_fn(api).await;
            )*
        };
    }

    // Execute all demos using the macro pattern
    run_demos!(
        demo_basic_web_search,
        demo_advanced_web_search,
        demo_file_search,
        demo_mcp_server,
        demo_multiple_tools,
        demo_function_calling,
        demo_image_generation,
        demo_code_interpreter,
        demo_tool_choice_control
    );
}

/// Print the reply of a step. A step that failed is counted, and the next one runs.
fn print_reply(name: &str, result: ApiResult<ResponseResult>) {
    match result {
        Ok(response) => {
            println!("{} {name} Response:", common::mark(&response));
            println!("{}", common::checked_answer(&response));
        }
        Err(e) => common::print_failure(name, &e),
    }
}

/// The vector store to search. Without one, say how to set it.
fn vector_store_id() -> Option<String> {
    let id = std::env::var("VECTOR_STORE_ID").ok();
    let id = id.filter(|id| !id.trim().is_empty());
    if id.is_none() {
        println!("⏭️ Skipped: set VECTOR_STORE_ID to the ID of a vector store with your files.");
    }
    id
}

fn setup_api() -> Result<OpenAIClient, Box<dyn std::error::Error>> {
    let api_key = common::try_get_api_key()?;

    OpenAIClient::new(api_key).map_err(Into::into)
}

async fn demo_basic_web_search(api: &OpenAIClient) {
    println!("\n📡 Example 1: Web Search Tool");
    println!("─────────────────────────────");

    let web_search_request = ResponseRequest::new_text(
        "gpt-6-luna",
        "What are the latest developments in quantum computing from 2025?",
    )
    .with_web_search()
    .with_max_tokens(2000);

    println!("🔍 Searching the web for quantum computing updates...");
    print_reply("Web Search", api.create_response(&web_search_request).await);
}

async fn demo_advanced_web_search(api: &OpenAIClient) {
    println!("\n🌐 Example 2: Advanced Web Search with Filters");
    println!("───────────────────────────────────────────────");

    let advanced_web_tool = ToolBuilder::web_search_advanced()
        .allowed_domains(vec!["arxiv.org".to_string(), "nature.com".to_string()])
        .search_context_size(WebSearchContextSize::High)
        .build();

    let filtered_search_request = ResponseRequest::new_text(
        "gpt-6-luna",
        "Find recent research papers on transformer architectures",
    )
    .with_enhanced_tool(advanced_web_tool)
    .with_max_tokens(2000);

    println!("🔬 Searching academic sources for transformer research...");
    print_reply(
        "Filtered Search",
        api.create_response(&filtered_search_request).await,
    );
}

async fn demo_file_search(api: &OpenAIClient) {
    println!("\n📂 Example 3: File Search with Vector Stores");
    println!("─────────────────────────────────────────────");

    let Some(vector_store_id) = vector_store_id() else {
        return;
    };
    let file_search_tool = ToolBuilder::file_search(vec![vector_store_id])
        .max_num_results(10)
        .build();

    let file_search_request = ResponseRequest::new_text(
        "gpt-6-luna",
        "What does the documentation say about batch processing?",
    )
    .with_enhanced_tool(file_search_tool)
    .with_max_tokens(2000);

    println!("📚 Searching uploaded files for batch processing information...");
    print_reply(
        "File Search",
        api.create_response(&file_search_request).await,
    );
}

async fn demo_mcp_server(api: &OpenAIClient) {
    println!("\n🔗 Example 4: Remote MCP Server Integration");
    println!("────────────────────────────────────────────");

    let mcp_tool = ToolBuilder::mcp("deepwiki", "https://mcp.deepwiki.com/mcp")
        .require_approval(McpApproval::Never)
        .build();

    let mcp_request = ResponseRequest::new_text(
        "gpt-6-luna",
        "What transport protocols are supported in the latest MCP specification?",
    )
    .with_enhanced_tool(mcp_tool)
    .with_max_tokens(2000);

    println!("🌐 Querying DeepWiki MCP server...");
    print_reply("MCP Server", api.create_response(&mcp_request).await);
}

async fn demo_multiple_tools(api: &OpenAIClient) {
    println!("\n🎯 Example 5: Multiple Tools Combined");
    println!("──────────────────────────────────────");

    let Some(vector_store_id) = vector_store_id() else {
        return;
    };
    let multi_tool_request = ResponseRequest::new_text(
        "gpt-6-luna",
        "Search the web for OpenAI's latest announcements and compare with any documentation we have"
    )
    .with_web_search()
    .with_file_search(vec![vector_store_id])
    .with_max_tokens(2000);

    println!("🔄 Using multiple tools simultaneously...");
    print_reply("Multi-Tool", api.create_response(&multi_tool_request).await);
}

async fn demo_function_calling(api: &OpenAIClient) {
    println!("\n⚡ Example 6: Function Calling with Enhanced Tools");
    println!("───────────────────────────────────────────────────");

    let function_tool = ToolBuilder::function("get_weather", "Get current weather for a location")
        .parameters(serde_json::json!({
            "type": "object",
            "properties": {
                "location": {
                    "type": "string",
                    "description": "City and country"
                }
            },
            "required": ["location"],
            "additionalProperties": false
        }))
        .strict(true)
        .build();

    let function_request = ResponseRequest::new_text(
        "gpt-6-luna",
        "What's the weather in Tokyo and search for recent weather patterns there?",
    )
    .with_enhanced_tool(function_tool)
    .with_web_search()
    .with_max_tokens(2000);

    println!("☁️ Checking weather and searching for patterns...");
    let response = match api.create_response(&function_request).await {
        Ok(response) => response,
        Err(e) => return common::print_failure("Function + Web Search", &e),
    };
    println!(
        "{} Function + Web Search Response:",
        common::mark(&response)
    );
    println!("{}", common::checked_answer(&response));
    if response.is_incomplete() {
        println!("⚠️ Any function call may be cut off too, so none is listed.");
        return;
    }
    let message = response.choices.first().map(|choice| &choice.message);
    for call in message
        .iter()
        .filter_map(|m| m.function_calls.as_ref())
        .flatten()
    {
        println!("🔧 Call {} with {}", call.name, call.arguments);
    }
}

async fn demo_image_generation(api: &OpenAIClient) {
    println!("\n🎨 Example 7: Image Generation Tool");
    println!("────────────────────────────────────");

    let image_tool = ToolBuilder::image_generation()
        .size("1024x1024")
        .quality("high")
        .build();

    // Only the reply of the modern API holds the image.
    let image_request = CreateResponseRequest::new_text(
        "gpt-6-luna",
        "Generate an image of a futuristic cybersecurity operations center",
    )
    .with_enhanced_tools(vec![image_tool])
    .with_max_tokens(2000);

    println!("🖼️ Generating image...");
    match api.create_response_v2(&image_request).await {
        Ok(response) => print_image_reply(&response),
        Err(e) => {
            common::print_problem(format_args!(
                "⚠️ Image generation not available in this context: {e}"
            ));
        }
    }
}

/// How many images a response holds, and how many it began but didn't finish
fn count_images(response: &ResponseObject) -> (usize, usize) {
    let calls = response.output.iter();
    let calls = calls.filter(|item| item.item_type == "image_generation_call");
    let (finished, unfinished): (Vec<_>, Vec<_>) =
        calls.partition(|call| call.status.as_deref().is_none_or(|s| s == "completed"));
    let has_image = |call: &&&ResponseItem| {
        let image = call.extra.get("result").and_then(|result| result.as_str());
        image.is_some_and(|image| !image.is_empty())
    };
    (finished.iter().filter(has_image).count(), unfinished.len())
}

fn print_image_reply(response: &ResponseObject) {
    let (images, unfinished) = count_images(response);
    let is_whole = response.is_completed() && !response.has_partial_message();
    if images == 0 || unfinished > 0 || response.refusal().is_some() || !is_whole {
        common::count_problem();
    }
    match images {
        0 => println!("⚠️ No finished image in the response"),
        count => println!("✅ Image Generation Response: {count} image(s)"),
    }
    if unfinished > 0 {
        println!("⚠️ Not finished: {unfinished} image(s)");
    }
    println!("{}", response.output_text());
    if let Some(refusal) = response.refusal() {
        println!("(The model refused: {refusal})");
    } else if response.is_completed() && !is_whole {
        println!("(The answer was cut off)");
    } else if !is_whole {
        println!("(The answer isn't complete: {:?})", response.status);
    }
}

async fn demo_code_interpreter(api: &OpenAIClient) {
    println!("\n💻 Example 8: Code Interpreter Tool");
    println!("────────────────────────────────────");

    let code_tool = ToolBuilder::code_interpreter().build();

    let code_request = ResponseRequest::new_text(
        "gpt-6-luna",
        "Calculate the first 20 Fibonacci numbers and analyze their growth rate",
    )
    .with_enhanced_tool(code_tool)
    .with_max_tokens(2000);

    println!("🧮 Running code interpreter...");
    print_reply("Code Interpreter", api.create_response(&code_request).await);
}

async fn demo_tool_choice_control(api: &OpenAIClient) {
    println!("\n🎛️ Example 9: Tool Choice Control");
    println!("──────────────────────────────────");

    use openai_rust_sdk::models::tools::EnhancedToolChoice;

    let controlled_request = ResponseRequest::new_text(
        "gpt-6-luna",
        "Tell me about Paris (use web search if needed)",
    )
    .with_web_search()
    .with_enhanced_tool_choice(EnhancedToolChoice::Required)
    .with_max_tokens(2000);

    println!("🎯 Forcing tool usage...");
    print_reply(
        "Controlled Tool",
        api.create_response(&controlled_request).await,
    );
}

fn print_summary() {
    common::print_end("✨ Enhanced Tools Demo Complete!");
    println!("💡 Key Takeaways:");
    println!("   • Web Search enables real-time internet data");
    println!("   • File Search queries your uploaded documents");
    println!("   • MCP servers provide external service integration");
    println!("   • Multiple tools can be combined in one request");
    println!("   • Tool choice can be controlled explicitly");
    println!("   • Advanced tools like image generation and code interpreter extend capabilities");
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    /// The problems that a completed response with these images counts
    fn problems(images: &[Value], message: &str) -> (usize, (usize, usize)) {
        let mut output = images.to_vec();
        output.push(
            json!({"type": "message", "role": "assistant", "status": message,
            "content": [{"type": "output_text", "text": "Here it is."}]}),
        );
        let response = json!({"id": "resp_1", "object": "response", "created_at": 1,
            "status": "completed", "model": "gpt-6-luna", "output": output});
        let response = serde_json::from_value(response).unwrap();
        let before = common::problems();
        print_image_reply(&response);
        (common::problems() - before, count_images(&response))
    }

    #[test]
    fn only_finished_images_count() {
        let _lock = common::PROBLEMS_LOCK.blocking_lock();
        let image = |status: &str| {
            json!({"type": "image_generation_call", "id": "ig_1", "status": status,
                "result": "aW1n"})
        };
        let (whole, partial) = (image("completed"), image("incomplete"));
        for (images, message, expected) in [
            (vec![whole.clone()], "completed", (0, (1, 0))),
            (vec![whole.clone()], "incomplete", (1, (1, 0))),
            (vec![partial.clone()], "completed", (1, (0, 1))),
            (vec![whole, partial], "completed", (1, (1, 1))),
            (vec![], "completed", (1, (0, 0))),
        ] {
            assert_eq!(problems(&images, message), expected, "{images:?} {message}");
        }
    }
}
