//! Stream operation functions for collecting and processing streams

use crate::error::Result;
use futures::Stream;
use futures::StreamExt as FuturesStreamExt;
use std::pin::Pin;

use super::processor::ended_early;
use super::types::ResponseStream;

/// Helper trait for streaming operations
pub trait ResponseStreamExt {
    /// Collect content from stream chunks, like [`collect_stream_response`]
    fn collect_content(self) -> Pin<Box<dyn futures::Future<Output = Result<String>> + Send>>;
}

impl ResponseStreamExt for ResponseStream {
    fn collect_content(self) -> Pin<Box<dyn futures::Future<Output = Result<String>> + Send>> {
        Box::pin(collect_stream_response(self))
    }
}

/// Collect the text of a stream. If it has several answers, this is the first one's.
///
/// The text doesn't tell whether the model refused, or whether the answer was cut off, for
/// example at the token limit. Read the chunks yourself to see `refusal` and `finish_reason`.
///
/// # Errors
///
/// Returns the error of the stream, or an error if it ends before the answer does.
pub async fn collect_stream_response(mut stream: ResponseStream) -> Result<String> {
    let mut content = String::new();
    let mut finished = false;

    while let Some(chunk_result) = FuturesStreamExt::next(&mut stream).await {
        let chunk = chunk_result?;

        for choice in chunk.choices.iter().filter(|choice| choice.index == 0) {
            if let Some(delta_content) = &choice.delta.content {
                content.push_str(delta_content);
            }

            // Check if we're done
            if choice.finish_reason.is_some() {
                finished = true;
                break;
            }
        }
    }

    if finished {
        Ok(content)
    } else {
        Err(ended_early())
    }
}
