//! Batch operation types for vector store files
//!
//! This module contains types and functions for managing batch operations
//! on multiple files within vector stores.

use crate::models::shared_traits::StatusEnum;
use crate::models::vector_stores::common_types::{
    ChunkingStrategy, FileAttributes, FileCounts, StatusChecker,
};
use crate::models::vector_stores::file_types::VectorStoreFileRequest;
use crate::models::vector_stores::status_types::VectorStoreFileBatchStatus;
use crate::{De, Ser, impl_status_methods};
use serde::{self, Deserialize, Serialize};

/// A vector store file batch represents a batch operation on multiple files
#[derive(Debug, Clone, Ser, De)]
pub struct VectorStoreFileBatch {
    /// The identifier, which can be referenced in API endpoints
    pub id: String,
    /// The object type, which is always "`vector_store.files_batch`"
    pub object: String,
    /// The Unix timestamp (in seconds) for when the vector store files batch was created
    pub created_at: u64,
    /// The ID of the vector store that the files are being added to
    pub vector_store_id: String,
    /// The status of the vector store files batch
    pub status: VectorStoreFileBatchStatus,
    /// The file counts for different processing states
    pub file_counts: FileCounts,
}

// Use macro to generate status checking methods
impl_status_methods!(VectorStoreFileBatch, VectorStoreFileBatchStatus, {
    is_completed => Completed,
    is_processing => InProgress,
    has_failed => Failed,
    was_cancelled => Cancelled,
});

impl VectorStoreFileBatch {
    /// Get the creation date as a formatted string
    #[must_use]
    pub fn created_at_formatted(&self) -> String {
        crate::models::vector_stores::common_types::utils::format_timestamp(self.created_at)
    }

    /// Get the percentage of files that have been completed. 0 for a new batch whose files
    /// aren't counted yet.
    #[must_use]
    pub fn progress_percentage(&self) -> f64 {
        if self.file_counts.total == 0 && !self.is_completed() {
            return 0.0;
        }
        self.file_counts.completion_percentage()
    }

    /// Check if all files in the batch have been processed, with or without success
    #[must_use]
    pub fn all_files_processed(&self) -> bool {
        // A new batch reports no files at all for a moment.
        let counted = self.file_counts.total > 0 || self.status.is_terminal();
        counted && self.file_counts.is_processing_complete()
    }
}

/// Request to create a vector store file batch: either `file_ids`, with settings for all of them,
/// or `files`, each with its own settings
#[derive(Debug, Clone, Ser, De)]
pub struct VectorStoreFileBatchRequest {
    /// A list of file IDs to be added to the vector store
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub file_ids: Vec<String>,
    /// Files with their own attributes or chunking strategy, instead of `file_ids`
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<VectorStoreFileRequest>,
    /// The chunking strategy for every file of `file_ids`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chunking_strategy: Option<ChunkingStrategy>,
    /// Attributes for every file of `file_ids`
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attributes: Option<FileAttributes>,
}

impl VectorStoreFileBatchRequest {
    /// Create a new vector store file batch request
    #[must_use]
    pub fn new(file_ids: Vec<String>) -> Self {
        Self {
            file_ids,
            files: Vec::new(),
            chunking_strategy: None,
            attributes: None,
        }
    }

    /// Set the chunking strategy for the files
    #[must_use]
    pub fn with_chunking_strategy(mut self, chunking_strategy: ChunkingStrategy) -> Self {
        self.chunking_strategy = Some(chunking_strategy);
        self
    }

    /// Add an attribute to filter searches by: a string, number or boolean
    #[must_use]
    pub fn with_attribute(
        mut self,
        key: impl Into<String>,
        value: impl Into<serde_json::Value>,
    ) -> Self {
        self.attributes
            .get_or_insert_default()
            .insert(key.into(), value.into());
        self
    }

    /// Create a batch of files with their own attributes or chunking strategy
    #[must_use]
    pub fn with_files(files: Vec<VectorStoreFileRequest>) -> Self {
        Self {
            files,
            ..Self::new(Vec::new())
        }
    }

    /// Add a file to the batch request. It joins `files` if there are any, and else `file_ids`,
    /// because the API takes only one of the two.
    #[must_use]
    pub fn add_file_id(mut self, file_id: impl Into<String>) -> Self {
        if self.files.is_empty() {
            self.file_ids.push(file_id.into());
        } else {
            self.files.push(VectorStoreFileRequest::new(file_id));
        }
        self
    }

    /// Check that the request has either `file_ids` or `files`. The settings for all files go only
    /// with `file_ids`: the API ignores them next to `files`. [`ChunkingStrategy::Other`] is only
    /// in replies, so it is refused too.
    pub fn validate(&self) -> Result<(), String> {
        let has_settings = self.chunking_strategy.is_some() || self.attributes.is_some();
        let problem = match (self.file_ids.is_empty(), self.files.is_empty()) {
            (true, true) => "The batch has no files",
            (false, false) => "Set either file_ids or files, not both",
            (true, false) if has_settings => {
                "Set the chunking strategy and attributes on each of the files instead"
            }
            _ => {
                ChunkingStrategy::check_request(self.chunking_strategy.as_ref())?;
                return self
                    .files
                    .iter()
                    .try_for_each(VectorStoreFileRequest::validate);
            }
        };
        Err(problem.to_string())
    }

    /// Get the number of files in the batch
    #[must_use]
    pub fn file_count(&self) -> usize {
        self.file_ids.len() + self.files.len()
    }

    /// Check if the batch request is empty
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.file_ids.is_empty() && self.files.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_vector_store_file_batch_status_methods() {
        let mut batch = VectorStoreFileBatch {
            id: "batch-123".to_string(),
            object: "vector_store.files_batch".to_string(),
            created_at: 1_640_995_200,
            vector_store_id: "vs-456".to_string(),
            status: VectorStoreFileBatchStatus::Completed,
            file_counts: FileCounts {
                in_progress: 0,
                completed: 5,
                failed: 1,
                cancelled: 0,
                total: 6,
            },
        };

        assert!(batch.is_completed());
        assert!(!batch.is_processing());
        assert!(!batch.has_failed());
        assert!(!batch.was_cancelled());
        assert!(batch.all_files_processed());
        assert!((batch.progress_percentage() - 83.33).abs() < 0.01); // 5/6 * 100

        // Test different statuses
        batch.status = VectorStoreFileBatchStatus::InProgress;
        assert!(!batch.is_completed());
        assert!(batch.is_processing());

        batch.status = VectorStoreFileBatchStatus::Failed;
        assert!(batch.has_failed());

        batch.status = VectorStoreFileBatchStatus::Cancelled;
        assert!(batch.was_cancelled());
    }

    #[test]
    fn test_vector_store_file_batch_with_processing_files() {
        let batch = VectorStoreFileBatch {
            id: "batch-123".to_string(),
            object: "vector_store.files_batch".to_string(),
            created_at: 1_640_995_200,
            vector_store_id: "vs-456".to_string(),
            status: VectorStoreFileBatchStatus::InProgress,
            file_counts: FileCounts {
                in_progress: 2,
                completed: 3,
                failed: 0,
                cancelled: 0,
                total: 5,
            },
        };

        assert!(batch.is_processing());
        assert!(!batch.all_files_processed());
        assert_eq!(batch.progress_percentage(), 60.0); // 3/5 * 100
    }

    #[test]
    fn test_vector_store_file_batch_request() {
        let file_ids = vec![
            "file-1".to_string(),
            "file-2".to_string(),
            "file-3".to_string(),
        ];
        let request = VectorStoreFileBatchRequest::new(file_ids.clone())
            .with_chunking_strategy(ChunkingStrategy::auto());

        assert_eq!(request.file_ids, file_ids);
        assert_eq!(request.chunking_strategy, Some(ChunkingStrategy::Auto));
        assert_eq!(request.file_count(), 3);
        assert!(!request.is_empty());
    }

    #[test]
    fn test_vector_store_file_batch_request_builder_pattern() {
        let request = VectorStoreFileBatchRequest::new(vec!["file-1".to_string()])
            .add_file_id("file-2")
            .add_file_id("file-3")
            .with_chunking_strategy(ChunkingStrategy::static_chunking(512, 64));

        assert_eq!(request.file_count(), 3);
        assert_eq!(request.file_ids[0], "file-1");
        assert_eq!(request.file_ids[1], "file-2");
        assert_eq!(request.file_ids[2], "file-3");

        if let Some(ChunkingStrategy::Static {
            max_chunk_size_tokens,
            chunk_overlap_tokens,
        }) = request.chunking_strategy
        {
            assert_eq!(max_chunk_size_tokens, 512);
            assert_eq!(chunk_overlap_tokens, 64);
        } else {
            panic!("Expected static chunking strategy");
        }
    }

    #[test]
    fn test_empty_batch_request() {
        let request = VectorStoreFileBatchRequest::new(vec![]);
        assert!(request.is_empty());
        assert_eq!(request.file_count(), 0);

        let request_with_file = request.add_file_id("file-1");
        assert!(!request_with_file.is_empty());
        assert_eq!(request_with_file.file_count(), 1);
    }

    #[test]
    fn test_batch_serialization() {
        let batch = VectorStoreFileBatch {
            id: "batch-123".to_string(),
            object: "vector_store.files_batch".to_string(),
            created_at: 1_640_995_200,
            vector_store_id: "vs-456".to_string(),
            status: VectorStoreFileBatchStatus::Completed,
            file_counts: FileCounts {
                in_progress: 0,
                completed: 5,
                failed: 0,
                cancelled: 0,
                total: 5,
            },
        };

        let json = serde_json::to_string(&batch).unwrap();
        assert!(json.contains("batch-123"));
        assert!(json.contains("vs-456"));
        assert!(json.contains("completed"));

        let deserialized: VectorStoreFileBatch = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.id, batch.id);
        assert_eq!(deserialized.vector_store_id, batch.vector_store_id);
        assert_eq!(deserialized.status, batch.status);
    }

    #[test]
    fn test_batch_request_serialization() {
        let request =
            VectorStoreFileBatchRequest::new(vec!["file-1".to_string(), "file-2".to_string()])
                .with_chunking_strategy(ChunkingStrategy::auto());

        let json = serde_json::to_string(&request).unwrap();
        assert!(json.contains("file-1"));
        assert!(json.contains("file-2"));
        assert!(json.contains("auto"));

        let deserialized: VectorStoreFileBatchRequest = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.file_ids, request.file_ids);
        assert_eq!(deserialized.chunking_strategy, request.chunking_strategy);
    }
}
