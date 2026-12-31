//! Frame HTTP byte streams for the SSE decoder.

use bytes::Bytes;
use eventsource_stream2::{Event, EventStreamError, Eventsource};
use futures::{Stream, StreamExt, stream};
use std::task::{Poll, ready};

/// Present a complete leading BOM to the decoder, even across HTTP chunks.
/// Stop polling on the first framing error: the decoder can retain the bad line.
pub(super) fn sse_events(
    chunks: impl Stream<Item = Result<Bytes, reqwest::Error>>,
) -> impl Stream<Item = Result<Event, EventStreamError<reqwest::Error>>> {
    const BOM: &[u8] = b"\xef\xbb\xbf";
    let mut chunks = Box::pin(chunks.fuse());
    let mut pending_line = false;
    let mut prefix = Vec::new();
    let mut started = false;
    let mut events = stream::poll_fn(move |cx| {
        loop {
            let item = ready!(chunks.as_mut().poll_next(cx));
            match &item {
                Some(Ok(chunk)) if !chunk.is_empty() => {
                    pending_line = !chunk.ends_with(b"\n");
                }
                None if std::mem::take(&mut pending_line) => {
                    // Validate the final line, including a partial BOM. A single
                    // line ending cannot dispatch an unterminated data field.
                    prefix.push(b'\n');
                    return Poll::Ready(Some(Ok(Bytes::from(std::mem::take(&mut prefix)))));
                }
                _ => {}
            }
            if started {
                return Poll::Ready(item);
            }
            let Some(Ok(chunk)) = item else {
                return Poll::Ready(item);
            };
            if chunk.is_empty() {
                continue;
            }

            // Only a possible one- or two-byte BOM prefix needs buffering.
            if prefix.is_empty() && (chunk.len() >= BOM.len() || !BOM.starts_with(&chunk)) {
                started = true;
                return Poll::Ready(Some(Ok(chunk)));
            }
            prefix.extend_from_slice(&chunk);
            if prefix.len() >= BOM.len() || !BOM.starts_with(&prefix) {
                started = true;
                return Poll::Ready(Some(Ok(Bytes::from(std::mem::take(&mut prefix)))));
            }
        }
    })
    .eventsource();

    let mut finished = false;
    stream::poll_fn(move |cx| {
        if finished {
            return Poll::Ready(None);
        }
        let item = ready!(events.poll_next_unpin(cx));
        finished = !matches!(item, Some(Ok(_)));
        Poll::Ready(item)
    })
}
