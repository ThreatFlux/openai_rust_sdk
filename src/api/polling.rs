//! Waiting for a job that OpenAI runs in the background

use crate::error::{OpenAIError, Result};
use std::time::Duration;
use tokio::time::{Instant, sleep, timeout};

/// Call `check` every `interval` until it gives a result, for at most `limit`.
///
/// The limit covers the pauses and the requests: one that is still running then is
/// dropped, and none starts later. A limit of zero checks once. `what` begins the
/// message of the timeout error.
pub async fn poll<T, F>(
    what: &str,
    interval: Duration,
    limit: Duration,
    mut check: impl FnMut() -> F + Send,
) -> Result<T>
where
    F: Future<Output = Result<Option<T>>> + Send,
    T: Send,
{
    let timed_out = || {
        let seconds = limit.as_secs();
        OpenAIError::Timeout(format!("{what} did not finish within {seconds} seconds"))
    };
    if limit.is_zero() {
        return check().await?.ok_or_else(timed_out);
    }
    let started = Instant::now();
    let finished = async {
        loop {
            if let Some(result) = check().await? {
                return Ok(result);
            }
            sleep(interval).await;
            if started.elapsed() >= limit {
                return Err(timed_out());
            }
        }
    };
    timeout(limit, finished)
        .await
        .unwrap_or_else(|_| Err(timed_out()))
}
