//! File Operations for Vector Stores
//!
//! This module contains demonstrations of file upload, batch operations, and monitoring.

use crate::common::{page_note, print_problem};
use crate::vector_stores_modules::utilities::{Created, expected_files};
use openai_rust_sdk::api::{files::FilesApi, vector_stores::VectorStoresApi};
use openai_rust_sdk::error::Result;
use openai_rust_sdk::models::files::{FilePurpose, FileUploadRequest};
use openai_rust_sdk::models::shared_traits::StatusEnum;
use openai_rust_sdk::models::vector_stores::{
    ChunkingStrategy, ListVectorStoreFilesParams, VectorStoreFile, VectorStoreFileBatch,
    VectorStoreFileBatchRequest, VectorStoreFileRequest, VectorStoreFileStatus,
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
        let submitted = batch_file_ids.len();
        let batch_request = VectorStoreFileBatchRequest::new(batch_file_ids)
            .with_chunking_strategy(ChunkingStrategy::auto());

        let file_batch = vector_stores_api
            .create_vector_store_file_batch_with_request(store_id, batch_request)
            .await?;

        println!("✅ Created file batch: {}", file_batch.id);
        println!("   Files in batch: {submitted}");
        println!("   Batch status: {:?}\n", file_batch.status);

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

        print_batch(&current_batch, submitted);
        if current_batch.status.is_terminal() {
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

/// Print how far a batch is and, once it ended, how it went. It counts as one problem if it lacks
/// any of the submitted files.
fn print_batch(batch: &VectorStoreFileBatch, submitted: usize) {
    let counts = &batch.file_counts;
    let expected = expected_files(submitted, counts);
    println!("   Batch status: {:?}", batch.status);
    println!(
        "   Progress: {}/{expected} completed, {}/{expected} failed",
        counts.completed, counts.failed
    );
    if !batch.status.is_terminal() {
        return;
    }
    let (complete, rate) = batch_result(batch, submitted);
    if complete {
        println!("✅ Batch processing completed!");
    } else {
        print_problem("⚠️ Batch processing ended, but not every file was added.");
    }
    println!("   Success rate: {rate:.1}%\n");
}

/// Whether a batch that ended added every submitted file, and what percentage of them it added
fn batch_result(batch: &VectorStoreFileBatch, submitted: usize) -> (bool, f64) {
    let completed = batch.file_counts.completed;
    let expected = expected_files(submitted, &batch.file_counts);
    let rate = f64::from(completed) * 100.0 / expected.max(1) as f64;
    (batch.is_completed() && completed as usize == expected, rate)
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common::{PROBLEMS_LOCK, problems};
    use serde_json::json;

    #[test]
    fn a_batch_is_measured_by_the_submitted_files() {
        let _lock = PROBLEMS_LOCK.blocking_lock();
        let result = |status: &str, completed: u32, total: u32| {
            let batch = json!({
                "id": "vsfb_1", "object": "vector_store.file_batch", "created_at": 1,
                "vector_store_id": "vs_1", "status": status, "file_counts": {"in_progress": 0,
                    "completed": completed, "failed": 0, "cancelled": 0, "total": total}
            });
            let batch = serde_json::from_value(batch).unwrap();
            let before = problems();
            print_batch(&batch, 2);
            let (complete, rate) = batch_result(&batch, 2);
            (complete, rate as u32, problems() - before)
        };
        assert_eq!(result("completed", 2, 2), (true, 100, 0));
        assert_eq!(result("completed", 1, 1), (false, 50, 1));
        assert_eq!(result("completed", 0, 0), (false, 0, 1));
        assert_eq!(result("cancelled", 2, 2), (false, 100, 1));
        assert_eq!(result("in_progress", 0, 0).2, 0);
    }
}
