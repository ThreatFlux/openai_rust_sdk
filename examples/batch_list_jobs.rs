#![allow(clippy::pedantic, clippy::nursery)]
//! Example: List and analyze recent batch jobs
//!
//! This example demonstrates how to:
//! - Connect to OpenAI's Batch API
//! - List the first page of batch jobs, and see whether there are more
//! - Display batch job details and statistics
//! - Count the jobs by status and analyze completion rates

use openai_rust_sdk::{
    api::{
        batch::{Batch, BatchApi, BatchList, BatchRequestCounts, BatchStatus},
        common::ApiClientConstructors,
    },
    error::Result,
};

mod common;

#[tokio::main]
async fn main() -> Result<()> {
    let api_key = common::get_api_key();
    let batch_api = BatchApi::new(&api_key)?;

    print_header();
    let batch_list = fetch_batch_jobs(&batch_api).await?;

    if batch_list.data.is_empty() && !batch_list.has_more {
        println!("No batch jobs found.");
        return Ok(());
    }

    let stats = display_batch_jobs(&batch_list.data);
    display_summary_statistics(&stats, common::page_note(batch_list.has_more));
    display_pagination_note(&batch_list);
    display_tips();

    Ok(())
}

/// Print the application header
fn print_header() {
    println!("\n🔄 Fetching Recent Batch Jobs from OpenAI\n");
    println!("{}", "=".repeat(60));
    println!("📋 Retrieving batch jobs...\n");
}

/// Fetch batch jobs from the API with error handling
async fn fetch_batch_jobs(batch_api: &BatchApi) -> Result<BatchList> {
    match batch_api.list_batches(None, None).await {
        Ok(batch_list) => {
            let note = common::page_note(batch_list.has_more);
            println!("Found {} batch job(s){note}\n", batch_list.data.len());
            println!("{}", "-".repeat(60));
            Ok(batch_list)
        }
        Err(e) => {
            handle_fetch_error(&e);
            Err(e)
        }
    }
}

/// Handle and display fetch errors
fn handle_fetch_error(error: &openai_rust_sdk::error::OpenAIError) {
    eprintln!("❌ Error fetching batch jobs: {error}");
    eprintln!("\nPossible causes:");
    eprintln!("  - Invalid API key");
    eprintln!("  - Network connectivity issues");
    eprintln!("  - API rate limits");
}

/// Display all batch jobs and return statistics
fn display_batch_jobs(batches: &[Batch]) -> BatchStatistics {
    let mut stats = BatchStatistics::default();

    for (idx, batch) in batches.iter().enumerate() {
        display_single_batch_job(batch, idx + 1);
        stats.update(batch);
        println!("\n{}", "-".repeat(60));
    }

    stats
}

/// Display details for a single batch job
fn display_single_batch_job(batch: &Batch, job_number: usize) {
    println!("\n📦 Batch Job #{job_number}");
    println!("   ID: {}", batch.id);
    println!("   Status: {:?}", batch.status);
    println!("   Endpoint: {}", batch.endpoint);
    println!("   Input File: {}", batch.input_file_id);

    display_optional_files(batch);
    display_timestamps(batch);
    display_request_statistics(&batch.request_counts);
    display_metadata(&batch.metadata);
}

/// Display optional output and error files
fn display_optional_files(batch: &Batch) {
    if let Some(output_file) = &batch.output_file_id {
        println!("   Output File: {output_file}");
    }

    if let Some(error_file) = &batch.error_file_id {
        println!("   ⚠️  Error File: {error_file}");
    }
}

/// Display batch job timestamps and duration
fn display_timestamps(batch: &Batch) {
    println!("   Created: {}", common::show_time(Some(batch.created_at)));

    if let Some(in_progress_at) = batch.in_progress_at {
        println!("   Started: {}", common::show_time(Some(in_progress_at)));
    }

    if let Some(completed_at) = batch.completed_at {
        println!("   Completed: {}", common::show_time(Some(completed_at)));
        display_duration(batch.in_progress_at, completed_at);
    }

    if let Some(failed_at) = batch.failed_at {
        println!("   ❌ Failed: {}", common::show_time(Some(failed_at)));
    }

    println!("   Expires: {}", common::show_time(batch.expires_at));
    println!("   Completion Window: {}", batch.completion_window);
}

/// Display duration between start and completion
fn display_duration(started: Option<u64>, completed: u64) {
    if let Some(started_time) = started {
        let duration = completed - started_time;
        println!("   Duration: {duration} seconds");
    }
}

/// Display request statistics for a batch job
fn display_request_statistics(counts: &BatchRequestCounts) {
    println!("\n   📊 Request Statistics:");
    if counts.total == 0 {
        println!("      Not reported");
        return;
    }
    println!("      Total: {}", counts.total);
    println!("      Completed: {}", counts.completed);
    println!("      Failed: {}", counts.failed);

    if let Some(success_rate) = success_rate(counts.completed, counts.failed) {
        println!("      Success Rate: {success_rate:.1}% of the finished requests");
    }
}

/// Whether requests of a batch failed. The counts can be missing, but not the file with the errors.
fn has_failures(batch: &Batch) -> bool {
    batch.request_counts.failed > 0 || batch.error_file_id.is_some()
}

/// Share of the finished requests that succeeded, in percent. `None` if none has finished.
fn success_rate(completed: u32, failed: u32) -> Option<f64> {
    let (completed, failed) = (f64::from(completed), f64::from(failed));
    let finished = completed + failed;
    (finished > 0.0).then_some(completed / finished * 100.0)
}

/// Display metadata if present
fn display_metadata(metadata: &Option<serde_json::Value>) {
    if let Some(metadata) = metadata
        && metadata.is_object()
        && let Some(obj) = metadata.as_object()
        && !obj.is_empty()
    {
        println!("\n   📎 Metadata:");
        for (key, value) in obj {
            println!("      {key}: {value}");
        }
    }
}

/// Display summary statistics
fn display_summary_statistics(stats: &BatchStatistics, page_note: &str) {
    println!("\n📈 Summary Statistics");
    println!("{}", "=".repeat(60));
    println!("Total Batches{page_note}: {}", stats.total);
    println!("Status Breakdown:");
    println!("  ✅ Completed: {}", stats.completed);
    if stats.completed_with_failures > 0 {
        let count = stats.completed_with_failures;
        println!("     ⚠️ With failed requests: {count}");
    }
    println!("  ⏳ In Progress: {}", stats.in_progress);
    println!("  ⏸️  Validating: {}", stats.validating);
    println!("  🔄 Finalizing: {}", stats.finalizing);
    println!("  ❌ Failed: {}", stats.failed);
    println!("  ⏰ Expired: {}", stats.expired);
    println!("  🛑 Cancelling: {}", stats.cancelling);
    println!("  🚫 Cancelled: {}", stats.cancelled);
    if stats.other > 0 {
        println!("  ❔ Other: {}", stats.other);
    }

    if let Some(rate) = success_rate(stats.requests_completed, stats.requests_failed) {
        println!("\nOverall Success Rate: {rate:.1}% of the finished requests");
    }
    if stats.without_counts > 0 {
        println!("Batches without reported counts: {}", stats.without_counts);
    }
}

/// Say whether these are all batch jobs
fn display_pagination_note(batches: &BatchList) {
    if batches.has_more {
        println!("\n📌 Note: There are more batch jobs. Use pagination to retrieve all.");
        if let Some(last_batch) = batches.data.last() {
            println!("   Last batch ID: {}", last_batch.id);
        }
    } else {
        println!("\n✅ Batch job retrieval complete!\n");
    }
}

/// Display helpful tips for users
fn display_tips() {
    println!("\n💡 Tip: To get details for a specific batch, use:");
    println!("   batch_api.get_batch_status(\"batch_id\").await");
    println!("\n💡 To retrieve results from a completed batch:");
    println!("   batch_api.get_batch_results(\"batch_id\").await");
}

/// Statistics tracker for batch jobs
#[derive(Default)]
struct BatchStatistics {
    total: usize,
    completed: usize,
    completed_with_failures: usize,
    in_progress: usize,
    validating: usize,
    finalizing: usize,
    failed: usize,
    expired: usize,
    cancelling: usize,
    cancelled: usize,
    /// Batches with a status that this example doesn't know
    other: usize,
    /// Batches whose requests aren't in the success rate
    without_counts: usize,
    requests_completed: u32,
    requests_failed: u32,
}

impl BatchStatistics {
    fn update(&mut self, batch: &Batch) {
        self.total += 1;
        self.without_counts += usize::from(batch.request_counts.total == 0);
        self.requests_completed += batch.request_counts.completed;
        self.requests_failed += batch.request_counts.failed;
        match batch.status {
            BatchStatus::Completed => {
                self.completed += 1;
                // A batch completes even if all its requests failed.
                self.completed_with_failures += usize::from(has_failures(batch));
            }
            BatchStatus::InProgress => self.in_progress += 1,
            BatchStatus::Validating => self.validating += 1,
            BatchStatus::Finalizing => self.finalizing += 1,
            BatchStatus::Failed => self.failed += 1,
            BatchStatus::Expired => self.expired += 1,
            BatchStatus::Cancelled => self.cancelled += 1,
            BatchStatus::Cancelling => self.cancelling += 1,
            _ => self.other += 1,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn batch(status: &str, completed: u32, failed: u32) -> Batch {
        serde_json::from_value(json!({
            "id": "batch_1", "object": "batch", "endpoint": "/v1/responses",
            "input_file_id": "file_1", "completion_window": "24h", "created_at": 0,
            "status": status,
            "request_counts": {"total": 10, "completed": completed, "failed": failed}
        }))
        .unwrap()
    }

    #[test]
    fn failed_requests_are_not_counted_as_successes() {
        let mut stats = BatchStatistics::default();
        stats.update(&batch("completed", 0, 10));
        stats.update(&batch("completed", 10, 0));
        assert_eq!((stats.completed, stats.completed_with_failures), (2, 1));
        assert_eq!((stats.requests_completed, stats.requests_failed), (10, 10));
        // Without counts the file with the errors tells.
        let mut without_counts = batch("completed", 0, 0);
        without_counts.request_counts.total = 0;
        without_counts.error_file_id = Some("file_2".to_string());
        stats.update(&without_counts);
        assert_eq!((stats.completed, stats.completed_with_failures), (3, 2));
        assert_eq!(stats.without_counts, 1);
        assert_eq!(success_rate(10, 10), Some(50.0));
        assert_eq!(success_rate(0, 0), None);
    }

    #[test]
    fn every_status_is_counted() {
        let mut stats = BatchStatistics::default();
        stats.update(&batch("cancelling", 1, 0));
        stats.update(&batch("brand_new", 0, 0));
        assert_eq!((stats.cancelling, stats.cancelled), (1, 0));
        assert_eq!((stats.other, stats.total), (1, 2));
    }
}
