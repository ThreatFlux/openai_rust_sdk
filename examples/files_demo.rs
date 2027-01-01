#![allow(
    clippy::too_many_lines,
    clippy::uninlined_format_args,
    clippy::cast_precision_loss,
    clippy::ignored_unit_patterns,
    clippy::missing_const_for_fn,
    clippy::inefficient_to_string
)]
//! # Files API Demo
//!
//! This example demonstrates how to use the `OpenAI` Files API for managing files
//! that other `OpenAI` services use, such as batch processing and file search.
//!
//! ## Features Demonstrated
//!
//! - **File Upload**: Upload files with different purposes
//! - **File Listing**: List and filter files by purpose
//! - **File Management**: Retrieve file metadata and content
//! - **File Operations**: Download and delete files
//! - **Bulk Operations**: Upload several files in parallel
//! - **Error Handling**: Proper error handling for file operations
//!
//! ## Usage
//!
//! ```bash
//! export OPENAI_API_KEY="your-api-key-here"
//! cargo run --example files_demo
//! ```
//!
//! The demo will:
//! 1. Create sample files for demonstration
//! 2. Upload files with different purposes
//! 3. List and filter files
//! 4. Download file content
//! 5. Demonstrate file management operations
//! 6. Clean up by deleting demo files
//!
//! The local files are in a temporary directory, so none of yours is overwritten or deleted.

mod common;
mod files_demo {
    pub mod advanced_operations;
    pub mod core_operations;
    pub mod demo_setup;
    pub mod utilities;

    pub use advanced_operations::*;
    pub use core_operations::*;
    pub use demo_setup::*;
    pub use utilities::*;
}

use openai_rust_sdk::api::files::FilesApi;

use files_demo::{
    DemoFiles, cleanup_demo_files, create_sample_files, initialize_demo, print_demo_summary,
    run_advanced_demos, run_core_demos,
};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (files_api, mut demo_files) = initialize_demo()?;
    let demos = run_all_demos(&files_api, &mut demo_files).await;
    common::check_part("The demo", demos);

    // Clean up even if a step failed
    println!("\n🧹 Cleaning up demo files...");
    cleanup_demo_files(&files_api, demo_files).await;

    print_demo_summary();
    Ok(common::finish()?)
}

/// Run the demos. What they create is in `demo_files`, also if one returns an error.
async fn run_all_demos(
    files_api: &FilesApi,
    demo_files: &mut DemoFiles,
) -> Result<(), Box<dyn std::error::Error>> {
    // Create sample files for demonstration
    println!("📝 Creating sample files in a temporary directory...");
    create_sample_files(demo_files).await?;

    run_core_demos(files_api, demo_files).await?;
    run_advanced_demos(files_api, demo_files).await
}
