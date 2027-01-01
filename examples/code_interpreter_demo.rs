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
//!
//! The demo deletes its container at the end. The report that it downloads stays in the current
//! directory, as `downloaded_analysis_report.txt` or, if that exists, with a number in the name.

use openai_rust_sdk::{
    api::{
        common::{ApiClientConstructors, StandardListParams},
        containers::ContainersApi,
    },
    client::OpenAIClient,
    models::{
        containers::{
            ContainerConfig, ContainerFileMetadata, ContainerMemoryLimit, ContainerStatus,
        },
        responses::ResponseRequest,
        tools::ToolBuilder,
    },
};
use std::{collections::HashSet, ffi::OsStr, path::Path};

mod common;

async fn demo_auto_mode(client: &OpenAIClient) -> Result<(), Box<dyn std::error::Error>> {
    println!("\n🤖 Example 1: Auto Mode (Model manages containers)");
    println!("──────────────────────────────────────────────────");

    let auto_code_tool = ToolBuilder::code_interpreter()
        .memory_limit(ContainerMemoryLimit::FourGb)
        .build();

    let auto_request = ResponseRequest::new_text(
        "gpt-6-luna",
        "Generate a dataset of 100 random points, fit a polynomial curve, and create a visualization. \
         Save the plot as 'curve_fit.png' and provide statistics about the fit quality."
    )
    .with_enhanced_tool(auto_code_tool)
    .with_max_tokens(2000);

    println!("📊 Running data analysis with auto-managed container...");
    match client.create_response(&auto_request).await {
        Ok(response) => {
            println!("{} Auto Mode Response:", common::mark(&response));
            println!("{}", common::checked_answer(&response));
        }
        Err(e) => {
            common::print_problem(format_args!("⚠️ Auto mode execution failed: {e}"));
        }
    }

    Ok(())
}

async fn demo_explicit_mode(
    containers_api: &ContainersApi,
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
    println!(
        "   Memory limit: {}",
        common::show(container.memory_limit.as_ref())
    );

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
    client: &OpenAIClient,
    container_id: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let explicit_code_tool = ToolBuilder::code_interpreter()
        .container_id(container_id)
        .build();

    let explicit_request = ResponseRequest::new_text(
        "gpt-6-luna",
        "Load the sample_data.csv file, analyze the trends by category, \
         create a time series visualization, and calculate growth rates. \
         Save your analysis as 'analysis_report.txt' and the visualization as 'trends.html'.",
    )
    .with_enhanced_tool(explicit_code_tool)
    .with_max_tokens(2000);

    println!("\n📈 Analyzing data in explicit container...");
    match client.create_response(&explicit_request).await {
        Ok(response) => {
            println!("{} Explicit Mode Response:", common::mark(&response));
            println!("{}", common::checked_answer(&response));
        }
        Err(e) => {
            common::print_problem(format_args!("⚠️ Explicit mode execution failed: {e}"));
        }
    }

    Ok(())
}

/// Print the files of a container, page by page, up to the page with a file of this name.
///
/// Returns that file, or `None` if no page has it. A list that breaks off is an error.
async fn find_file(
    containers_api: &ContainersApi,
    container_id: &str,
    name: &str,
) -> Result<Option<ContainerFileMetadata>, Box<dyn std::error::Error>> {
    let mut params = StandardListParams::default();
    let mut cursors = HashSet::new();
    loop {
        let page = containers_api
            .list_files_with_params(container_id, &params)
            .await?;
        for file in &page.data {
            println!("  - {} ({} bytes) [{}]", file.path, file.bytes, file.id);
        }
        let is_named = |file: &ContainerFileMetadata| {
            Path::new(&file.path).file_name() == Some(OsStr::new(name))
        };
        if let Some(file) = page.data.iter().find(|file| is_named(file)) {
            return Ok(Some(file.clone()));
        }
        if !page.has_more {
            return Ok(None);
        }
        let last = page
            .last_id
            .or_else(|| Some(page.data.last()?.id.clone()))
            .ok_or("the file list goes on, but it has no cursor")?;
        if !cursors.insert(last.clone()) {
            return Err("the file list repeats a cursor".into());
        }
        params.after = Some(last);
    }
}

async fn demo_file_management(
    containers_api: &ContainersApi,
    container_id: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    println!("\n📥 Example 3: File Management");
    println!("────────────────────────────");

    println!("📂 Files in container:");
    if let Some(result_file) =
        find_file(containers_api, container_id, "analysis_report.txt").await?
    {
        println!("\n⬇️ Downloading analysis_report.txt...");
        let content = containers_api
            .download_file(container_id, &result_file.id)
            .await?;
        let content_str = String::from_utf8(content)?;
        println!("📄 File contents:\n{content_str}");

        // This copy stays when the container is deleted.
        let output_path = common::ReservedFile::new("downloaded_analysis_report.txt")?
            .save(content_str.as_bytes())?;
        println!("💾 Saved to: {}", output_path.display());
    } else {
        common::print_problem("\n⚠️ The container has no analysis_report.txt to download.");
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
    println!(
        "   Last activity: {}",
        common::show_time(container.last_active_at)
    );
    let minutes = container.expires_after.and_then(|after| after.minutes);
    println!(
        "   Expires after minutes without activity: {}",
        common::show(minutes)
    );

    Ok(())
}

async fn demo_multi_step_analysis(
    client: &OpenAIClient,
    container_id: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    println!("\n🔬 Example 5: Multi-Step Analysis with Citations");
    println!("────────────────────────────────────────────────");

    let analysis_code_tool = ToolBuilder::code_interpreter()
        .container_id(container_id)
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
    .with_max_tokens(2000);

    println!("🔍 Running comprehensive analysis...");
    match client.create_response(&complex_request).await {
        Ok(response) => {
            println!("{} Analysis Response:", common::mark(&response));
            println!("{}", common::checked_answer(&response));
        }
        Err(e) => {
            common::print_problem(format_args!("⚠️ Complex analysis failed: {e}"));
        }
    }

    Ok(())
}

/// List the containers, and delete the one of this demo
async fn demo_cleanup(containers_api: &ContainersApi, container_id: &str) {
    println!("\n🧹 Cleanup");
    println!("──────────");

    // The container is deleted even if the list fails.
    common::check_part(
        "Listing the containers",
        list_containers(containers_api).await,
    );

    println!("\n🗑️ Deleting container {container_id}...");
    match containers_api.delete_container(container_id).await {
        Ok(()) => println!("✅ Container deleted"),
        Err(e) => common::print_failure("Deleting the container", &e),
    }
}

async fn list_containers(containers_api: &ContainersApi) -> Result<(), Box<dyn std::error::Error>> {
    let container_list = containers_api.list_containers(None).await?;
    let active = container_list.data.iter().filter(|container| {
        matches!(
            container.status,
            ContainerStatus::Running | ContainerStatus::Active
        )
    });
    println!(
        "📦 Active containers: {}{}",
        active.count(),
        common::page_note(container_list.has_more)
    );
    for c in &container_list.data {
        println!("  - {} ({:?})", c.id, c.status);
    }
    Ok(())
}

fn print_demo_summary() {
    common::print_end("✨ Code Interpreter Demo Complete!");
    println!("💡 Key Takeaways:");
    println!("   • Auto mode creates and manages containers automatically");
    println!("   • Explicit mode gives you full control over container lifecycle");
    println!("   • Containers can persist files across multiple executions");
    println!("   • Containers expire after 20 minutes of inactivity");
    println!("   • Files can be uploaded/downloaded for data exchange");
}

async fn run_all_demos(
    containers_api: &ContainersApi,
    client: &OpenAIClient,
) -> Result<(), Box<dyn std::error::Error>> {
    demo_auto_mode(client).await?;
    let container = demo_explicit_mode(containers_api).await?;
    // The container is deleted even if a step fails.
    let demos = run_container_demos(containers_api, client, &container.id).await;
    common::check_part("The demo", demos);
    demo_cleanup(containers_api, &container.id).await;
    print_demo_summary();
    Ok(())
}

async fn run_container_demos(
    containers_api: &ContainersApi,
    client: &OpenAIClient,
    container_id: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    upload_sample_data(containers_api, container_id).await?;
    analyze_with_container(client, container_id).await?;
    demo_file_management(containers_api, container_id).await?;
    demo_container_lifecycle(containers_api, container_id).await?;
    demo_multi_step_analysis(client, container_id).await?;
    Ok(())
}

fn initialize_apis(
    api_key: String,
) -> Result<(ContainersApi, OpenAIClient), Box<dyn std::error::Error>> {
    let containers_api = ContainersApi::new(api_key.clone())?;
    let client = OpenAIClient::new(api_key)?;
    Ok((containers_api, client))
}

fn print_header() {
    println!("🐍 Code Interpreter Demo");
    println!("=======================");
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let api_key = common::try_get_api_key()?;
    print_header();
    let (containers_api, client) = initialize_apis(api_key)?;
    run_all_demos(&containers_api, &client).await?;
    Ok(common::finish()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};
    use wiremock::{
        Mock, MockServer, ResponseTemplate,
        matchers::{method, path, query_param, query_param_is_missing},
    };

    /// A page with one file. The next one starts after `last_id`.
    fn page(name: &str, last_id: Option<&str>, has_more: bool) -> Value {
        json!({"object": "list", "first_id": name, "last_id": last_id, "has_more": has_more,
            "data": [{"id": format!("cfile_{name}"), "object": "container.file", "bytes": 1,
                "container_id": "cntr_1", "created_at": 1, "source": "assistant",
                "path": format!("/mnt/data/{name}")}]})
    }

    /// Look for `report.txt` in a list with these pages
    async fn find(first: Value, second: Value) -> Result<Option<String>, String> {
        let server = MockServer::start().await;
        let files = || Mock::given(method("GET")).and(path("/v1/containers/cntr_1/files"));
        files()
            .and(query_param_is_missing("after"))
            .respond_with(ResponseTemplate::new(200).set_body_json(first))
            .mount(&server)
            .await;
        files()
            .and(query_param("after", "one"))
            .respond_with(ResponseTemplate::new(200).set_body_json(second))
            .mount(&server)
            .await;
        let api = ContainersApi::new_with_base_url("test-key", &server.uri()).unwrap();
        let file = find_file(&api, "cntr_1", "report.txt").await;
        file.map(|file| file.map(|file| file.id))
            .map_err(|error| error.to_string())
    }

    #[tokio::test]
    async fn a_file_on_a_later_page_is_found() {
        let first = || page("data.csv", Some("one"), true);
        let report = Some("cfile_report.txt".to_string());
        let found = find(first(), page("report.txt", Some("two"), false)).await;
        assert_eq!(found, Ok(report.clone()));
        let found = find(page("report.txt", None, true), json!({})).await;
        assert_eq!(found, Ok(report));
        let found = find(first(), page("old-report.txt", None, false)).await;
        assert_eq!(found, Ok(None));
    }

    #[tokio::test]
    async fn a_file_list_that_breaks_off_is_an_error() {
        let first = || page("data.csv", Some("one"), true);
        let repeated = find(first(), first()).await.unwrap_err();
        assert!(repeated.contains("repeats"), "{repeated}");
        let empty = json!({"object": "list", "data": [], "has_more": true});
        let missing = find(first(), empty).await.unwrap_err();
        assert!(missing.contains("no cursor"), "{missing}");
    }
}
