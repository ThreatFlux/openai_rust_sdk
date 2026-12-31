//! File operations for batch processing
//!
//! This module handles file upload and download operations for batch processing,
//! including batch file uploads, result downloads, and error file handling.

use crate::api::base::HttpClient;
use crate::api::rest::path;
use crate::api::shared_utilities::FormBuilder;
use crate::error::{OpenAIError, Result};
use crate::models::files::{FilePurpose, FileUploadRequest};
use std::path::Path;
use tokio::fs;

use super::models::{Batch, FileUploadResponse};
use super::types::BatchStatus;

/// File operations implementation for batch processing
pub struct FileOperations<'a> {
    /// HTTP client for making API requests
    pub http_client: &'a HttpClient,
}

impl<'a> FileOperations<'a> {
    /// Creates a new FileOperations instance
    pub fn new(http_client: &'a HttpClient) -> Self {
        Self { http_client }
    }

    /// Uploads a JSONL file for batch processing: a `.jsonl` file of at most 200 MB that isn't empty
    pub async fn upload_batch_file(&self, file_path: &Path) -> Result<FileUploadResponse> {
        let file_contents = crate::helpers::read_bytes(file_path).await?;

        let filename = file_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("batch_input.jsonl");

        let request =
            FileUploadRequest::new(file_contents, filename.to_string(), FilePurpose::Batch);
        request.validate().map_err(OpenAIError::invalid_request)?;

        let form = FormBuilder::create_jsonl_upload_form(
            request.file,
            request.filename,
            "batch".to_string(),
        )?;

        self.http_client.post_multipart("/v1/files", form).await
    }

    /// Downloads a file by its ID
    pub async fn download_file(&self, file_id: &str) -> Result<String> {
        self.http_client
            .get_text(&path(&["files", file_id, "content"])?)
            .await
    }

    /// Retrieves the results of a batch, one JSON line for each request that ran.
    ///
    /// Batches that expired or were cancelled have results too, though not for every request.
    pub async fn get_batch_results(&self, batch_id: &str) -> Result<String> {
        let batch = self.get_batch_status(batch_id).await?;

        let output_file_id = batch
            .output_file_id
            .as_deref()
            .ok_or_else(|| no_output_file(&batch))?;

        self.download_file(output_file_id).await
    }

    /// Retrieves error information for a batch (if any errors occurred), as JSON lines.
    ///
    /// These are the requests that failed. For a batch that failed as a whole, for example
    /// because its input file is invalid, they are the errors in the batch itself. If it names
    /// none, that is an error.
    pub async fn get_batch_errors(&self, batch_id: &str) -> Result<Option<String>> {
        let batch = self.get_batch_status(batch_id).await?;

        self.errors_of(&batch).await
    }

    /// The errors of a batch's requests, or else of the batch itself
    async fn errors_of(&self, batch: &Batch) -> Result<Option<String>> {
        if let Some(file_id) = &batch.error_file_id {
            return self.download_file(file_id).await.map(Some);
        }
        let errors = batch.errors.as_ref().and_then(|errors| errors.get("data"));
        let lines: Vec<_> = errors
            .and_then(serde_json::Value::as_array)
            .into_iter()
            .flatten()
            .map(ToString::to_string)
            .collect();
        if lines.is_empty() && batch.status == BatchStatus::Failed {
            return Err(OpenAIError::ApiError {
                status: 400,
                message: format!("Batch {} failed without saying why", batch.id),
            });
        }
        Ok((!lines.is_empty()).then(|| lines.join("\n") + "\n"))
    }

    /// Downloads and saves batch results to a local file
    pub async fn download_batch_results(
        &self,
        batch_id: &str,
        output_path: &Path,
    ) -> Result<usize> {
        let results = self.get_batch_results(batch_id).await?;

        crate::helpers::write_string(output_path, &results).await?;

        let line_count = results.lines().count();
        Ok(line_count)
    }

    /// Downloads and saves batch errors to a local file (if any errors occurred)
    pub async fn download_batch_errors(&self, batch_id: &str, error_path: &Path) -> Result<usize> {
        if let Some(errors) = self.get_batch_errors(batch_id).await? {
            crate::helpers::write_string(error_path, &errors).await?;

            let line_count = errors.lines().count();
            Ok(line_count)
        } else {
            Ok(0)
        }
    }

    /// Downloads and saves all batch files (results and errors) to a directory.
    ///
    /// Returns the number of results and of errors, as [`get_batch_errors`](Self::get_batch_errors)
    /// has them. If every request or the batch as a whole failed, the results file is empty.
    pub async fn download_all_batch_files(
        &self,
        batch_id: &str,
        output_dir: &Path,
    ) -> Result<(usize, usize)> {
        fs::create_dir_all(output_dir).await.map_err(|e| {
            OpenAIError::FileError(format!(
                "Failed to create output directory {}: {}",
                output_dir.display(),
                e
            ))
        })?;

        let batch = self.get_batch_status(batch_id).await?;
        let errors = self.errors_of(&batch).await?;
        let results = match &batch.output_file_id {
            Some(file_id) => self.download_file(file_id).await?,
            None if errors.is_none() => return Err(no_output_file(&batch)),
            None => String::new(),
        };
        let results_path = output_dir.join(format!("{batch_id}_results.jsonl"));
        crate::helpers::write_string(&results_path, &results).await?;

        let Some(errors) = errors else {
            return Ok((results.lines().count(), 0));
        };
        let errors_path = output_dir.join(format!("{batch_id}_errors.jsonl"));
        crate::helpers::write_string(&errors_path, &errors).await?;
        Ok((results.lines().count(), errors.lines().count()))
    }

    /// Helper method to get batch status (used internally)
    async fn get_batch_status(&self, batch_id: &str) -> Result<Batch> {
        self.http_client.get(&path(&["batches", batch_id])?).await
    }
}

/// The error for a batch without results
fn no_output_file(batch: &Batch) -> OpenAIError {
    OpenAIError::ApiError {
        status: 400,
        message: format!(
            "Batch {} has no output file. Status: {}",
            batch.id, batch.status
        ),
    }
}
