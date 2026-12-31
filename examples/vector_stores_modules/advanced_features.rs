//! Advanced Vector Store Features
//!
//! This module demonstrates advanced vector store features including expiration policies,
//! chunking strategies, metadata management, and monitoring.

use crate::vector_stores_modules::utilities::Created;
use crate::vector_stores_modules::utilities::expected_files;
use openai_rust_sdk::api::vector_stores::VectorStoresApi;
use openai_rust_sdk::error::Result;
use openai_rust_sdk::models::vector_stores::{
    ChunkingStrategy, ExpirationPolicy, VectorStore, VectorStoreRequest,
};
use std::collections::HashMap;

/// Demo 12: Advanced Features
pub async fn demo_advanced_features(
    vector_stores_api: &VectorStoresApi,
    created: &mut Created,
) -> Result<()> {
    println!("🔬 Demo 12: Advanced Features");
    println!("-----------------------------");

    let advanced_request = VectorStoreRequest::builder()
        .name("Advanced Feature Demo")
        .file_ids(created.files.clone())
        .expires_after(ExpirationPolicy::new_days(30))
        .chunking_strategy(ChunkingStrategy::static_chunking(1024, 128))
        .metadata({
            let mut meta = HashMap::new();
            meta.insert("project".to_string(), "demo".to_string());
            meta.insert("version".to_string(), "1.0".to_string());
            meta.insert("environment".to_string(), "development".to_string());
            meta
        })
        .build();

    let advanced_store = vector_stores_api
        .create_vector_store(advanced_request)
        .await?;
    created.stores.push(advanced_store.id.clone());
    println!("✅ Created advanced vector store: {}", advanced_store.id);
    println!("   Features enabled:");
    println!("   - Custom expiration policy (30 days without activity)");
    println!("   - Large chunk size (1024 tokens, 128 overlap)");
    println!("   - Rich metadata (3 entries)");
    println!("   - Pre-loaded with {} files\n", created.files.len());

    println!("⏳ Waiting for advanced vector store to be ready...");
    match vector_stores_api
        .wait_for_vector_store_ready(&advanced_store.id, Some(60), Some(5))
        .await
    {
        Ok(store) => print_processed_store(&store, created.files.len()),
        Err(e) => {
            crate::common::print_problem(format_args!(
                "⚠️ Timeout or error waiting for vector store: {e}"
            ));
        }
    }
    println!();

    Ok(())
}

/// Print how a vector store ended up once its files are processed. It counts as one problem if it
/// lacks any of the submitted files.
fn print_processed_store(store: &VectorStore, submitted: usize) {
    let counts = &store.file_counts;
    let expected = expected_files(submitted, counts);
    if !store.is_ready() {
        crate::common::print_problem("⚠️ Vector store is not ready");
    } else if (counts.completed as usize) < expected {
        // A store is ready even if some of its files failed. Its counts may not list every file.
        crate::common::print_problem("⚠️ Vector store is ready, but without all of its files");
    } else {
        println!("✅ Vector store is ready!");
    }
    println!("   Status: {:?}", store.status);
    println!("   Files processed: {}/{expected}", counts.completed);
    if counts.failed > 0 {
        println!("   Files failed: {}", counts.failed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common::{PROBLEMS_LOCK, problems};
    use serde_json::json;

    #[test]
    fn a_store_without_every_submitted_file_counts_once() {
        let _lock = PROBLEMS_LOCK.blocking_lock();
        let counted = |status: &str, completed: u32, failed: u32| {
            let total = completed + failed;
            let store = json!({
                "id": "vs_1", "object": "vector_store", "created_at": 1, "usage_bytes": 1,
                "status": status, "file_counts": {"in_progress": 0, "completed": completed,
                    "failed": failed, "cancelled": 0, "total": total}
            });
            let before = problems();
            print_processed_store(&serde_json::from_value(store).unwrap(), 3);
            problems() - before
        };
        assert_eq!(counted("completed", 3, 0), 0);
        assert_eq!(counted("completed", 1, 0), 1);
        assert_eq!(counted("completed", 2, 1), 1);
        assert_eq!(counted("expired", 2, 1), 1);
    }
}
