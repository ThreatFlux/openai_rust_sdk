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
//! cargo run --example enhanced_tools_demo
//! ```

use openai_rust_sdk::{
    client::OpenAIClient,
    models::{
        responses::ResponseRequest,
        responses_v2::CreateResponseRequest,
        tools::{McpApproval, ToolBuilder, WebSearchContextSize},
    },
};

mod common;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let api = setup_api()?;

    println!("🛠️ Enhanced Tools Demo");
    println!("======================");

    run_all_demos(&api).await?;
    print_summary();

    Ok(common::finish()?)
}

async fn run_all_demos(api: &OpenAIClient) -> Result<(), Box<dyn std::error::Error>> {
    // Use macro to reduce cyclomatic complexity by eliminating branching
    macro_rules! run_demos {
        ($($demo_fn:ident),*) => {
            $(
                $demo_fn(api).await?;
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

    Ok(())
}

fn setup_api() -> Result<OpenAIClient, Box<dyn std::error::Error>> {
    let api_key = common::try_get_api_key()?;

    OpenAIClient::new(api_key).map_err(Into::into)
}

async fn demo_basic_web_search(api: &OpenAIClient) -> Result<(), Box<dyn std::error::Error>> {
    println!("\n📡 Example 1: Web Search Tool");
    println!("─────────────────────────────");

    let web_search_request = ResponseRequest::new_text(
        "gpt-6-luna",
        "What are the latest developments in quantum computing from 2025?",
    )
    .with_web_search()
    .with_max_tokens(2000);

    println!("🔍 Searching the web for quantum computing updates...");
    let response = api.create_response(&web_search_request).await?;
    println!("{} Web Search Response:", common::mark(&response));
    println!("{}", common::checked_answer(&response));

    Ok(())
}

async fn demo_advanced_web_search(api: &OpenAIClient) -> Result<(), Box<dyn std::error::Error>> {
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
    let response = api.create_response(&filtered_search_request).await?;
    println!("{} Filtered Search Response:", common::mark(&response));
    println!("{}", common::checked_answer(&response));

    Ok(())
}

async fn demo_file_search(api: &OpenAIClient) -> Result<(), Box<dyn std::error::Error>> {
    println!("\n📂 Example 3: File Search with Vector Stores");
    println!("─────────────────────────────────────────────");

    let vector_store_ids = vec!["vs_example123".to_string()];
    let file_search_tool = ToolBuilder::file_search(vector_store_ids)
        .max_num_results(10)
        .build();

    let file_search_request = ResponseRequest::new_text(
        "gpt-6-luna",
        "What does the documentation say about batch processing?",
    )
    .with_enhanced_tool(file_search_tool)
    .with_max_tokens(2000);

    println!("📚 Searching uploaded files for batch processing information...");
    match api.create_response(&file_search_request).await {
        Ok(response) => {
            println!("{} File Search Response:", common::mark(&response));
            println!("{}", common::checked_answer(&response));
        }
        // The ID is a placeholder, so this is what happens until you use your own.
        Err(e) if e.to_string().contains("vs_example123") => {
            println!("⚠️ File search needs the ID of one of your vector stores: {e}");
        }
        Err(e) => common::print_failure("File search", &e),
    }

    Ok(())
}

async fn demo_mcp_server(api: &OpenAIClient) -> Result<(), Box<dyn std::error::Error>> {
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
    match api.create_response(&mcp_request).await {
        Ok(response) => {
            println!("{} MCP Server Response:", common::mark(&response));
            println!("{}", common::checked_answer(&response));
        }
        Err(e) => {
            common::print_problem(format_args!("⚠️ MCP server query failed: {e}"));
        }
    }

    Ok(())
}

async fn demo_multiple_tools(api: &OpenAIClient) -> Result<(), Box<dyn std::error::Error>> {
    println!("\n🎯 Example 5: Multiple Tools Combined");
    println!("──────────────────────────────────────");

    let vector_store_ids = vec!["vs_example123".to_string()];
    let multi_tool_request = ResponseRequest::new_text(
        "gpt-6-luna",
        "Search the web for OpenAI's latest announcements and compare with any documentation we have"
    )
    .with_web_search()
    .with_file_search(vector_store_ids)
    .with_max_tokens(2000);

    println!("🔄 Using multiple tools simultaneously...");
    let response = api.create_response(&multi_tool_request).await?;
    println!("{} Multi-Tool Response:", common::mark(&response));
    println!("{}", common::checked_answer(&response));

    Ok(())
}

async fn demo_function_calling(api: &OpenAIClient) -> Result<(), Box<dyn std::error::Error>> {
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
    let response = api.create_response(&function_request).await?;
    println!(
        "{} Function + Web Search Response:",
        common::mark(&response)
    );
    println!("{}", common::checked_answer(&response));
    if response.is_incomplete() {
        println!("⚠️ Any function call may be cut off too, so none is listed.");
        return Ok(());
    }
    let message = response.choices.first().map(|choice| &choice.message);
    for call in message
        .iter()
        .filter_map(|m| m.function_calls.as_ref())
        .flatten()
    {
        println!("🔧 Call {} with {}", call.name, call.arguments);
    }

    Ok(())
}

async fn demo_image_generation(api: &OpenAIClient) -> Result<(), Box<dyn std::error::Error>> {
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
        Ok(response) => {
            let images = response.output.iter().filter(|item| {
                let image = item.extra.get("result").and_then(|result| result.as_str());
                item.item_type == "image_generation_call" && image.is_some_and(|i| !i.is_empty())
            });
            let count = images.count();
            if count == 0 || response.refusal().is_some() || !response.is_completed() {
                common::count_problem();
            }
            match count {
                0 => println!("⚠️ No image was generated"),
                count => println!("✅ Image Generation Response: {count} image(s)"),
            }
            println!("{}", response.output_text());
            if let Some(refusal) = response.refusal() {
                println!("(The model refused: {refusal})");
            } else if !response.is_completed() {
                println!("(The answer isn't complete: {:?})", response.status);
            }
        }
        Err(e) => {
            common::print_problem(format_args!(
                "⚠️ Image generation not available in this context: {e}"
            ));
        }
    }

    Ok(())
}

async fn demo_code_interpreter(api: &OpenAIClient) -> Result<(), Box<dyn std::error::Error>> {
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
    match api.create_response(&code_request).await {
        Ok(response) => {
            println!("{} Code Interpreter Response:", common::mark(&response));
            println!("{}", common::checked_answer(&response));
        }
        Err(e) => {
            common::print_problem(format_args!("⚠️ Code interpreter not available: {e}"));
        }
    }

    Ok(())
}

async fn demo_tool_choice_control(api: &OpenAIClient) -> Result<(), Box<dyn std::error::Error>> {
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
    let response = api.create_response(&controlled_request).await?;
    println!("{} Controlled Tool Response:", common::mark(&response));
    println!("{}", common::checked_answer(&response));

    Ok(())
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
