//! File Operations for Vector Stores
//!
//! This module contains demonstrations of file upload, batch operations, and monitoring.

use crate::common::{page_note, print_problem};
use crate::vector_stores_modules::utilities::Created;
use openai_rust_sdk::api::{files::FilesApi, vector_stores::VectorStoresApi};
use openai_rust_sdk::error::Result;
use openai_rust_sdk::models::files::{FilePurpose, FileUploadRequest};
use openai_rust_sdk::models::shared_traits::StatusEnum;
use openai_rust_sdk::models::vector_stores::{
    ChunkingStrategy, ListVectorStoreFilesParams, VectorStoreFile, VectorStoreFileBatchRequest,
    VectorStoreFileRequest, VectorStoreFileStatus,
};
use std::time::Duration;
use tokio::time;

/// How often to look whether files are processed, and how long to wait in between
const MAX_ATTEMPTS: u8 = 12;
const INTERVAL: Duration = Duration::from_secs(5);

/// Demo 3: Uploading Files for Vector Store
pub async fn demo_file_upload(files_api: &FilesApi, created: &mut Created) {
    println!("📁 Demo 3: Uploading Files for Vector Store");
    println!("-------------------------------------------");

    let sample_files = vec![
        (
            "knowledge_base_1.txt",
            "This is the first knowledge base document containing important information about AI and machine learning.",
        ),
        (
            "knowledge_base_2.txt",
            "This is the second knowledge base document with details about natural language processing and embeddings.",
        ),
        (
            "knowledge_base_3.txt",
            "This is the third knowledge base document covering vector databases and retrieval systems.",
        ),
    ];

    for (filename, content) in sample_files {
        let upload_request = FileUploadRequest::new(
            content.as_bytes().to_vec(),
            filename.to_string(),
            FilePurpose::Assistants,
        );

        match files_api.upload_file(upload_request).await {
            Ok(file) => {
                println!("✅ Uploaded file: {} ({})", file.filename, file.id);
                created.files.push(file.id);
            }
            Err(e) => {
                print_problem(format_args!("❌ Failed to upload {filename}: {e}"));
            }
        }
    }

    println!("   Total files uploaded: {}\n", created.files.len());
}

/// Demo 4: Adding Files to Vector Store (Individual)
pub async fn demo_individual_file_add(
    vector_stores_api: &VectorStoresApi,
    store_id: &str,
    file_ids: &[String],
) -> Result<()> {
    println!("🔗 Demo 4: Adding Files to Vector Store (Individual)");
    println!("----------------------------------------------------");

    if let Some(first_file_id) = file_ids.first() {
        let file_request = VectorStoreFileRequest::new(first_file_id)
            .with_chunking_strategy(ChunkingStrategy::static_chunking(256, 25));

        let vector_store_file = vector_stores_api
            .create_vector_store_file(store_id, file_request)
            .await?;

        println!("Attached file: {}", vector_store_file.id);
        println!("   File ID: {first_file_id}");
        let file = wait_for_file(vector_stores_api, store_id, vector_store_file).await?;
        print_processed_file(&file);
    }

    Ok(())
}

/// Wait until a file is processed. Returns its last known state if that takes too long.
async fn wait_for_file(
    vector_stores_api: &VectorStoresApi,
    store_id: &str,
    mut file: VectorStoreFile,
) -> Result<VectorStoreFile> {
    for _ in 1..MAX_ATTEMPTS {
        if file.status.is_terminal() {
            break;
        }
        time::sleep(INTERVAL).await;
        file = vector_stores_api
            .retrieve_vector_store_file(store_id, &file.id)
            .await?;
    }
    Ok(file)
}

/// Print how a file ended up. Only a completed one was added.
fn print_processed_file(file: &VectorStoreFile) {
    match &file.status {
        VectorStoreFileStatus::Completed => println!("✅ Added file to vector store"),
        VectorStoreFileStatus::InProgress => {
            print_problem("⏰ Timeout waiting for the file to be processed");
        }
        _ => print_problem("❌ The file was not added to the vector store"),
    }
    println!("   Status: {:?}", file.status);
    if let Some((code, message)) = file.error_details() {
        println!("   Error: {code}: {message}");
    }
    println!("   Usage: {} bytes\n", file.usage_bytes);
}

/// Demo 5: Batch File Upload
pub async fn demo_batch_upload(
    vector_stores_api: &VectorStoresApi,
    store_id: &str,
    file_ids: &[String],
) -> Result<()> {
    println!("📦 Demo 5: Batch File Upload");
    println!("----------------------------");

    if file_ids.len() > 1 {
        let batch_file_ids = file_ids[1..].to_vec();
        let batch_request = VectorStoreFileBatchRequest::new(batch_file_ids.clone())
            .with_chunking_strategy(ChunkingStrategy::auto());

        let file_batch = vector_stores_api
            .create_vector_store_file_batch_with_request(store_id, batch_request)
            .await?;

        println!("✅ Created file batch: {}", file_batch.id);
        println!("   Files in batch: {}", file_batch.file_counts.total);
        println!("   Batch status: {:?}\n", file_batch.status);

        let submitted = batch_file_ids.len();
        demo_monitor_batch_processing(vector_stores_api, store_id, &file_batch.id, submitted)
            .await?;
    }

    Ok(())
}

/// Demo 6: Monitoring Batch Processing
pub async fn demo_monitor_batch_processing(
    vector_stores_api: &VectorStoresApi,
    store_id: &str,
    batch_id: &str,
    submitted: usize,
) -> Result<()> {
    println!("⏳ Demo 6: Monitoring Batch Processing");
    println!("-------------------------------------");

    let mut attempts = 0;

    loop {
        let current_batch = vector_stores_api
            .retrieve_vector_store_file_batch(store_id, batch_id)
            .await?;

        println!("   Batch status: {:?}", current_batch.status);
        println!(
            "   Progress: {}/{} completed, {}/{} failed",
            current_batch.file_counts.completed,
            current_batch.file_counts.total,
            current_batch.file_counts.failed,
            current_batch.file_counts.total
        );

        if current_batch.status.is_terminal() {
            let counts = &current_batch.file_counts;
            if counts.total == 0 {
                print_problem("⚠️ Batch processing ended, but it reports no files.\n");
                break;
            }
            let expected = submitted.max(counts.total as usize);
            if current_batch.is_completed() && counts.completed as usize == expected {
                println!("✅ Batch processing completed!");
            } else {
                print_problem("⚠️ Batch processing ended, but not every file was added.");
            }
            println!(
                "   Success rate: {:.1}%\n",
                current_batch.progress_percentage()
            );
            break;
        }

        attempts += 1;
        if attempts >= MAX_ATTEMPTS {
            print_problem("⏰ Timeout waiting for batch to complete\n");
            break;
        }

        time::sleep(INTERVAL).await;
    }

    Ok(())
}

/// Demo 7: Listing and Filtering Files
pub async fn demo_list_filter_files(
    vector_stores_api: &VectorStoresApi,
    store_id: &str,
) -> Result<()> {
    println!("📋 Demo 7: Listing and Filtering Files");
    println!("--------------------------------------");

    let all_files = vector_stores_api
        .list_vector_store_files(store_id, None)
        .await?;
    println!(
        "✅ Files in vector store: {}{}",
        all_files.data.len(),
        page_note(all_files.has_more)
    );

    let completed_params = ListVectorStoreFilesParams::new()
        .with_filter(VectorStoreFileStatus::Completed)
        .with_limit(10);

    let completed_files = vector_stores_api
        .list_vector_store_files(store_id, Some(completed_params))
        .await?;

    let note = page_note(completed_files.has_more);
    println!("   Completed files: {}{note}", completed_files.data.len());
    println!(
        "   Total usage: {} bytes{note}",
        completed_files.total_usage_bytes()
    );

    for file in &completed_files.data {
        println!("   - {} ({})", file.id, file.usage_bytes);
    }
    println!();

    Ok(())
}

/// Combined file operations demo
pub async fn demo_file_operations(
    vector_stores_api: &VectorStoresApi,
    store_id: &str,
    file_ids: &[String],
) -> Result<()> {
    demo_individual_file_add(vector_stores_api, store_id, file_ids).await?;
    demo_batch_upload(vector_stores_api, store_id, file_ids).await?;
    demo_list_filter_files(vector_stores_api, store_id).await?;
    Ok(())
}
