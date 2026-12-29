#![allow(clippy::pedantic, clippy::nursery)]
//! # Code Interpreter Demo
//!
//! This example demonstrates how to use the Code Interpreter tool with container management
//! to execute Python code in sandboxed environments.
//!
//! Usage:
//! ```bash
//! export OPENAI_API_KEY=your_api_key_here
//! cargo run --example code_interpreter_demo
//! ```

use openai_rust_sdk::{
    api::{common::ApiClientConstructors, containers::ContainersApi, responses::ResponsesApi},
    models::{
        containers::{ContainerConfig, ContainerMemoryLimit, ContainerMode},
        responses::ResponseRequest,
        tools::ToolBuilder,
    },
};
use std::{env, path::Path};
use tokio::fs;

async fn demo_auto_mode(responses_api: &ResponsesApi) -> Result<(), Box<dyn std::error::Error>> {
    println!("\n🤖 Example 1: Auto Mode (Model manages containers)");
    println!("──────────────────────────────────────────────────");

    let auto_code_tool = ToolBuilder::code_interpreter()
        .container_mode(ContainerMode::Auto)
        .language("python")
        .libraries(vec![
            "numpy".to_string(),
            "pandas".to_string(),
            "matplotlib".to_string(),
            "scipy".to_string(),
        ])
        .max_execution_time_ms(10000)
        .include_citations(true)
        .build();

    let auto_request = ResponseRequest::new_text(
        "gpt-6-luna",
        "Generate a dataset of 100 random points, fit a polynomial curve, and create a visualization. \
         Save the plot as 'curve_fit.png' and provide statistics about the fit quality."
    )
    .with_enhanced_tool(auto_code_tool)
    .with_max_tokens(500);

    println!("📊 Running data analysis with auto-managed container...");
    match responses_api.create_response(&auto_request).await {
        Ok(response) => {
            println!("✅ Auto Mode Response:");
            println!("{}", response.output_text());

            if let Some(first_choice) = response.choices.first()
                && let Some(tool_calls) = &first_choice.message.tool_calls
            {
                println!("\n📁 Files created during execution:");
                for call in tool_calls {
                    println!("  - {}: {}", call.name, call.id);
                }
            }
        }
        Err(e) => {
            println!("⚠️ Auto mode execution failed: {e}");
        }
    }

    Ok(())
}

async fn demo_explicit_mode(
    containers_api: &ContainersApi,
    responses_api: &ResponsesApi,
) -> Result<openai_rust_sdk::models::containers::Container, Box<dyn std::error::Error>> {
    println!("\n🎯 Example 2: Explicit Mode (Manual container management)");
    println!("────────────────────────────────────────────────────────");

    let container_config = ContainerConfig::new("data-science-container")
        .with_memory_limit(ContainerMemoryLimit::FourGb)
        .with_expires_after_minutes(20);

    println!("🔨 Creating container with custom configuration...");
    let container = containers_api.create_container(container_config).await?;
    println!("✅ Container created: {}", container.id);
    println!("   Status: {:?}", container.status);
    println!("   Memory limit: {:?}", container.memory_limit);

    upload_sample_data(containers_api, &container.id).await?;
    analyze_with_container(responses_api, &container.id).await?;

    Ok(container)
}

async fn upload_sample_data(
    containers_api: &ContainersApi,
    container_id: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    println!("\n📤 Uploading sample data to container...");
    let sample_data = r"date,value,category
2024-01-01,100,A
2024-01-02,150,B
2024-01-03,130,A
2024-01-04,180,B
2024-01-05,165,A
2024-01-06,195,B
2024-01-07,145,A
2024-01-08,210,B
2024-01-09,175,A
2024-01-10,225,B";

    let file = containers_api
        .upload_file_content(
            container_id,
            "sample_data.csv",
            sample_data.as_bytes().to_vec(),
        )
        .await?;
    println!("✅ File uploaded: {} ({})", file.path, file.id);

    Ok(())
}

async fn analyze_with_container(
    responses_api: &ResponsesApi,
    container_id: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let explicit_code_tool = ToolBuilder::code_interpreter()
        .container_id(container_id)
        .include_citations(true)
        .persist_container(true)
        .build();

    let explicit_request = ResponseRequest::new_text(
        "gpt-6-luna",
        "Load the sample_data.csv file, analyze the trends by category, \
         create a time series visualization, and calculate growth rates. \
         Save your analysis as 'analysis_report.txt' and the visualization as 'trends.html'.",
    )
    .with_enhanced_tool(explicit_code_tool)
    .with_max_tokens(500);

    println!("\n📈 Analyzing data in explicit container...");
    match responses_api.create_response(&explicit_request).await {
        Ok(response) => {
            println!("✅ Explicit Mode Response:");
            println!("{}", response.output_text());
        }
        Err(e) => {
            println!("⚠️ Explicit mode execution failed: {e}");
        }
    }

    Ok(())
}

async fn demo_file_management(
    containers_api: &ContainersApi,
    container_id: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    println!("\n📥 Example 3: File Management");
    println!("────────────────────────────");

    let files = containers_api.list_files(container_id).await?;
    println!("📂 Files in container:");
    for file in &files.data {
        println!("  - {} ({} bytes) [{}]", file.path, file.bytes, file.id);
    }

    if let Some(result_file) = files
        .data
        .iter()
        .find(|f| f.path.ends_with("analysis_report.txt"))
    {
        println!("\n⬇️ Downloading analysis_report.txt...");
        let content = containers_api
            .download_file(container_id, &result_file.id)
            .await?;
        let content_str = String::from_utf8(content)?;
        println!("📄 File contents:\n{content_str}");

        let output_path = Path::new("downloaded_analysis_report.txt");
        fs::write(output_path, content_str).await?;
        println!("💾 Saved to: {}", output_path.display());
    }

    Ok(())
}

async fn demo_container_lifecycle(
    containers_api: &ContainersApi,
    container_id: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    println!("\n♻️ Example 4: Container Lifecycle");
    println!("──────────────────────────────────");

    let container = containers_api.get_container(container_id).await?;
    println!("📊 Container status:");
    println!("   Status: {:?}", container.status);
    println!("   Last activity: {:?}", container.last_active_at);
    println!("   Expires after: {:?}", container.expires_after);

    Ok(())
}

async fn demo_multi_step_analysis(
    responses_api: &ResponsesApi,
    container_id: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    println!("\n🔬 Example 5: Multi-Step Analysis with Citations");
    println!("────────────────────────────────────────────────");

    let analysis_code_tool = ToolBuilder::code_interpreter()
        .container_id(container_id)
        .include_citations(true)
        .persist_container(true)
        .build();

    let complex_request = ResponseRequest::new_text(
        "gpt-6-luna",
        "Perform a comprehensive analysis:\n\
         1. Generate synthetic sales data for 12 months\n\
         2. Apply seasonal decomposition\n\
         3. Forecast next 3 months using ARIMA\n\
         4. Create an interactive dashboard\n\
         5. Document all findings with proper citations",
    )
    .with_enhanced_tool(analysis_code_tool)
    .with_max_tokens(800);

    println!("🔍 Running comprehensive analysis...");
    match responses_api.create_response(&complex_request).await {
        Ok(response) => {
            println!("✅ Analysis Response:");
            println!("{}", response.output_text());

            if let Some(first_choice) = response.choices.first()
                && let Some(tool_calls) = &first_choice.message.tool_calls
                && !tool_calls.is_empty()
            {
                println!("\n📚 Citations:");
                for (i, call) in tool_calls.iter().enumerate() {
                    println!("  [{}] {} - {}", i + 1, call.name, call.id);
                }
            }
        }
        Err(e) => {
            println!("⚠️ Complex analysis failed: {e}");
        }
    }

    Ok(())
}

async fn demo_cleanup(
    containers_api: &ContainersApi,
    container_id: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    println!("\n🧹 Cleanup");
    println!("──────────");

    let container_list = containers_api.list_containers(None).await?;
    println!("📦 Active containers: {}", container_list.data.len());
    for c in &container_list.data {
        println!("  - {} ({:?})", c.id, c.status);
    }

    println!("\n🗑️ Deleting container {container_id}...");
    containers_api.delete_container(container_id).await?;
    println!("✅ Container deleted");

    Ok(())
}

fn print_demo_summary() {
    println!("\n✨ Code Interpreter Demo Complete!");
    println!("💡 Key Takeaways:");
    println!("   • Auto mode creates and manages containers automatically");
    println!("   • Explicit mode gives you full control over container lifecycle");
    println!("   • Containers can persist files across multiple executions");
    println!("   • Code execution includes citations for transparency");
    println!("   • Containers expire after 20 minutes of inactivity");
    println!("   • Files can be uploaded/downloaded for data exchange");
}

async fn run_all_demos(
    containers_api: &ContainersApi,
    responses_api: &ResponsesApi,
) -> Result<(), Box<dyn std::error::Error>> {
    demo_auto_mode(responses_api).await?;
    let container = demo_explicit_mode(containers_api, responses_api).await?;
    run_container_demos(containers_api, responses_api, &container.id).await?;
    demo_cleanup(containers_api, &container.id).await?;
    print_demo_summary();
    Ok(())
}

async fn run_container_demos(
    containers_api: &ContainersApi,
    responses_api: &ResponsesApi,
    container_id: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    demo_file_management(containers_api, container_id).await?;
    demo_container_lifecycle(containers_api, container_id).await?;
    demo_multi_step_analysis(responses_api, container_id).await?;
    Ok(())
}

fn initialize_apis(
    api_key: String,
) -> Result<(ContainersApi, ResponsesApi), Box<dyn std::error::Error>> {
    let containers_api = ContainersApi::new(api_key.clone())?;
    let responses_api = ResponsesApi::new(api_key)?;
    Ok((containers_api, responses_api))
}

fn get_api_key() -> Result<String, Box<dyn std::error::Error>> {
    env::var("OPENAI_API_KEY").map_err(|_| {
        "OPENAI_API_KEY environment variable not set. Please set it with: export OPENAI_API_KEY=your_key_here".into()
    })
}

fn print_header() {
    println!("🐍 Code Interpreter Demo");
    println!("=======================");
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let api_key = get_api_key()?;
    print_header();
    let (containers_api, responses_api) = initialize_apis(api_key)?;
    run_all_demos(&containers_api, &responses_api).await?;
    Ok(())
}
