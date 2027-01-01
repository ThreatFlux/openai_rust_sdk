//! Core batch operations for OpenAI batch processing
//!
//! This module contains the main batch operations including creation, status checking,
//! cancellation, listing, and completion waiting.

use crate::api::base::HttpClient;
use crate::api::polling::poll;
use crate::api::rest::path;
use crate::error::Result;
use reqwest::Method;
use std::time::Duration;

use super::models::{Batch, BatchList, CreateBatchRequest};
use super::types::BatchStatus;

/// Core batch operations implementation
pub struct BatchOperations<'a> {
    /// HTTP client for making API requests
    pub http_client: &'a HttpClient,
}

impl<'a> BatchOperations<'a> {
    /// Creates a new BatchOperations instance
    pub fn new(http_client: &'a HttpClient) -> Self {
        Self { http_client }
    }

    /// Creates a new batch processing job
    pub async fn create_batch(&self, input_file_id: &str, endpoint: &str) -> Result<Batch> {
        self.create_batch_with_metadata(input_file_id, endpoint, None)
            .await
    }

    /// Creates a new batch processing job with optional metadata
    pub async fn create_batch_with_metadata(
        &self,
        input_file_id: &str,
        endpoint: &str,
        metadata: Option<serde_json::Value>,
    ) -> Result<Batch> {
        let mut request = CreateBatchRequest::new(input_file_id, endpoint);
        request.metadata = metadata;
        self.create_batch_with_request(&request).await
    }

    /// Create a batch with all options of the request.
    ///
    /// The request is sent once, whatever the client's retry policy is, because a retry after a
    /// timeout could run the batch twice.
    pub async fn create_batch_with_request(&self, request: &CreateBatchRequest) -> Result<Batch> {
        let request = self
            .http_client
            .request(Method::POST, "/v1/batches")
            .json(request)?;
        Ok(request.without_retries().send().await?.data)
    }

    /// Retrieves the current status of a batch
    pub async fn get_batch_status(&self, batch_id: &str) -> Result<Batch> {
        self.http_client.get(&path(&["batches", batch_id])?).await
    }

    /// Cancels a batch that is currently processing
    pub async fn cancel_batch(&self, batch_id: &str) -> Result<Batch> {
        let reply = self
            .http_client
            .request(Method::POST, path(&["batches", batch_id, "cancel"])?)
            .send()
            .await?;
        Ok(reply.data)
    }

    /// Lists one page of batches, 20 by default. `last_id` is the `after` of the next page.
    pub async fn list_batches(&self, limit: Option<u32>, after: Option<&str>) -> Result<BatchList> {
        let mut params = Vec::new();

        if let Some(limit) = limit {
            params.push(("limit".to_string(), limit.to_string()));
        }

        if let Some(after) = after {
            params.push(("after".to_string(), after.to_string()));
        }

        self.http_client
            .get_with_query("/v1/batches", &params)
            .await
    }

    /// Waits until a batch is over, polling the status at regular intervals.
    ///
    /// Check `status` on the result, as the batch can also have failed, expired or been cancelled.
    ///
    /// `max_wait_secs` (24 hours by default) covers the pauses and the requests. With 0 the
    /// status is checked once.
    ///
    /// # Errors
    ///
    /// Returns [`Timeout`](crate::OpenAIError::Timeout) when the batch isn't finished by then, and an error if
    /// a request fails.
    pub async fn wait_for_completion(
        &self,
        batch_id: &str,
        poll_interval_secs: Option<u64>,
        max_wait_secs: Option<u64>,
    ) -> Result<Batch> {
        let interval = Duration::from_secs(poll_interval_secs.unwrap_or(30));
        let limit = Duration::from_secs(max_wait_secs.unwrap_or(24 * 60 * 60));
        poll(&format!("Batch {batch_id}"), interval, limit, || async {
            let batch = self.get_batch_status(batch_id).await?;
            let finished = matches!(
                batch.status,
                BatchStatus::Completed
                    | BatchStatus::Failed
                    | BatchStatus::Expired
                    | BatchStatus::Cancelled
            );
            Ok(finished.then_some(batch))
        })
        .await
    }
}
