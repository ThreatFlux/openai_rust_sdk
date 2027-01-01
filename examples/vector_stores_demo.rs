#![allow(clippy::pedantic, clippy::nursery)]
//! # Vector Stores API Demo
//!
//! This example demonstrates the complete OpenAI Vector Stores API functionality,
//! including creating vector stores, managing files, batch operations, and
//! advanced features like expiration policies and chunking strategies.
//!
//! ## Features Demonstrated
//!
//! - Creating vector stores with various configurations
//! - Managing individual files and batch operations
//! - Monitoring processing status and file counts
//! - Using different chunking strategies for optimal embeddings
//! - Setting up expiration policies for automatic cleanup
//! - Error handling and best practices
//!
//! ## Prerequisites
//!
//! Set your OpenAI API key:
//! ```bash
//! export OPENAI_API_KEY="your-api-key-here"
//! ```
//!
//! ## Usage
//!
//! ```bash
//! cargo run --example vector_stores_demo
//! ```

mod common;
mod vector_stores_modules;

use openai_rust_sdk::error::{OpenAIError, Result};
use vector_stores_modules::utilities::{
    Created, demo_cleanup, initialize_apis, print_summary, run_demo_workflow,
};

#[tokio::main]
async fn main() -> Result<()> {
    let api_key = common::try_get_api_key().map_err(OpenAIError::Authentication)?;

    let (vector_stores_api, files_api) = initialize_apis(&api_key).await?;
    let mut created = Created::default();
    let workflow = run_demo_workflow(&vector_stores_api, &files_api, &mut created).await;
    common::check_part("The demo", workflow);
    demo_cleanup(&files_api, &vector_stores_api, &created).await;

    print_summary();
    common::finish().map_err(OpenAIError::Unknown)
}
