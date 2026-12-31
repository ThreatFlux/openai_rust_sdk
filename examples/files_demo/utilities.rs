//! Utility constants, data structures and helper functions for the files demo

use crate::common::print_problem;
use openai_rust_sdk::api::files::FilesApi;
use openai_rust_sdk::models::files::{FilePurpose, FileUploadRequest};
use std::path::{Path, PathBuf};
use tempfile::TempDir;

/// Sample batch processing data
pub const SAMPLE_BATCH_DATA: &str = r#"{"custom_id": "request-1", "method": "POST", "url": "/v1/chat/completions", "body": {"model": "gpt-6-luna", "messages": [{"role": "user", "content": "Hello, world!"}], "max_completion_tokens": 50}}
{"custom_id": "request-2", "method": "POST", "url": "/v1/chat/completions", "body": {"model": "gpt-6-luna", "messages": [{"role": "user", "content": "What is AI?"}], "max_completion_tokens": 100}}
{"custom_id": "request-3", "method": "POST", "url": "/v1/chat/completions", "body": {"model": "gpt-6-luna", "messages": [{"role": "user", "content": "Explain quantum computing."}], "max_completion_tokens": 150}}"#;

/// Sample document for file search
pub const SAMPLE_DOCUMENT: &str = r"# OpenAI API Documentation

## Overview
The OpenAI API provides access to powerful AI models for various tasks including:
- Text generation and completion
- Code generation and analysis  
- Image generation and editing
- Audio transcription and generation
- Embeddings for semantic search

## Authentication
All API requests require an API key in the Authorization header:
```
Authorization: Bearer YOUR_API_KEY
```

## Rate Limits
- Free tier: 3 requests per minute
- Paid tier: Varies by model and subscription

## Models Available
- GPT-6.2 Sol: Complex tasks
- GPT-6 Luna: Fast and efficient for most use cases
- GPT Image 2.6: Image generation
- GPT Transcribe: Speech-to-text conversion

## Best Practices
1. Use appropriate models for your use case
2. Implement proper error handling
3. Respect rate limits
4. Use caching when possible
5. Monitor usage and costs";

/// The files of this run, to delete at the end
#[derive(Debug)]
pub struct DemoFiles {
    pub uploaded_file_ids: Vec<String>,
    /// Holds every local file of the demo, and nothing else. So the clean-up can't delete a file
    /// of yours.
    local: TempDir,
}

impl DemoFiles {
    pub fn new() -> std::io::Result<Self> {
        Self::new_in(&std::env::temp_dir())
    }

    /// Create the directory for the local files in another one
    pub fn new_in(parent: &Path) -> std::io::Result<Self> {
        Ok(Self {
            uploaded_file_ids: Vec::new(),
            local: tempfile::Builder::new()
                .prefix("files_demo_")
                .tempdir_in(parent)?,
        })
    }

    pub fn add_uploaded(&mut self, file_id: String) {
        self.uploaded_file_ids.push(file_id);
    }

    /// The path of a local file
    pub fn path(&self, name: &str) -> PathBuf {
        self.local.path().join(name)
    }

    /// Delete the local files
    pub fn delete_local(self) {
        println!("   🗑️  Deleting local files...");
        let directory = self.local.path().display().to_string();
        match self.local.close() {
            Ok(()) => println!("      ✅ Deleted {}", directory),
            Err(e) => print_problem(format_args!(
                "      ❌ Failed to delete {}: {}",
                directory, e
            )),
        }
    }
}

/// Helper function to format file sizes in human-readable format
pub fn human_readable_size(bytes: u64) -> String {
    let bytes = bytes as f64;
    if bytes < 1024.0 {
        format!("{} B", bytes)
    } else if bytes < 1024.0 * 1024.0 {
        format!("{:.1} KB", bytes / 1024.0)
    } else if bytes < 1024.0 * 1024.0 * 1024.0 {
        format!("{:.1} MB", bytes / (1024.0 * 1024.0))
    } else {
        format!("{:.1} GB", bytes / (1024.0 * 1024.0 * 1024.0))
    }
}

/// Helper function to upload a single file with error handling
pub async fn upload_file_with_logging(
    files_api: &FilesApi,
    file_name: &str,
    purpose: FilePurpose,
    description: &str,
    demo_files: &mut DemoFiles,
) -> Result<(), Box<dyn std::error::Error>> {
    println!("   📤 Uploading {}...", description);
    let request = FileUploadRequest::from_file_path(&demo_files.path(file_name), purpose).await?;

    match files_api.upload_file(request).await {
        Ok(file) => {
            println!(
                "      ✅ {} uploaded: {} ({})",
                description,
                file.id,
                file.size_human_readable()
            );
            demo_files.add_uploaded(file.id);
        }
        Err(e) => print_problem(format_args!(
            "      ❌ Failed to upload {}: {}",
            description, e
        )),
    }
    Ok(())
}

/// Clean up demo files
pub async fn cleanup_demo_files(files_api: &FilesApi, demo_files: DemoFiles) {
    // Delete uploaded files
    println!("   🗑️  Deleting uploaded files...");
    for file_id in &demo_files.uploaded_file_ids {
        match files_api.delete_file(file_id).await {
            Ok(response) if response.deleted => {
                println!("      ✅ Deleted file: {}", file_id);
            }
            Ok(_) => {
                print_problem(format_args!(
                    "      ⚠️  File deletion not confirmed: {}",
                    file_id
                ));
            }
            Err(e) => {
                print_problem(format_args!(
                    "      ❌ Failed to delete file {}: {}",
                    file_id, e
                ));
            }
        }
    }

    demo_files.delete_local();
}
