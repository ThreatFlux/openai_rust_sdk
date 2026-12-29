//! Server-sent event framing, as the HTML standard defines it

use crate::error::{OpenAIError, Result};
use futures::{Stream, StreamExt};
use reqwest::header::CONTENT_TYPE;
use std::collections::VecDeque;
use std::fmt::Display;
use std::time::Duration;

/// One server-sent event
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SseEvent {
    /// Event name. `message` if the server gives none.
    pub event: String,
    /// The `data` lines, joined with line feeds
    pub data: String,
    /// The last event ID that the stream has set, or an empty string
    pub id: String,
    /// Reconnection time that came with this event
    pub retry: Option<Duration>,
}

/// Splits the bytes of a stream into events
#[derive(Default)]
struct Decoder {
    /// Bytes of a line that hasn't ended yet
    line: Vec<u8>,
    /// Whether the last byte was a carriage return, which a line feed may complete
    after_return: bool,
    /// Whether the first line, which can carry a byte order mark, has been read
    started: bool,
    /// The event being read
    event: SseEvent,
}

impl Decoder {
    /// Read a chunk and queue the events it completes
    fn push(&mut self, mut chunk: &[u8], events: &mut VecDeque<SseEvent>) {
        if self.after_return && !chunk.is_empty() {
            self.after_return = false;
            chunk = chunk.strip_prefix(b"\n").unwrap_or(chunk);
        }
        while let Some(end) = chunk.iter().position(|byte| matches!(byte, b'\n' | b'\r')) {
            self.line.extend_from_slice(&chunk[..end]);
            let line = std::mem::take(&mut self.line);
            events.extend(self.end_line(&line));

            let rest = &chunk[end + 1..];
            let returned = chunk[end] == b'\r';
            self.after_return = returned && rest.is_empty();
            chunk = if returned {
                rest.strip_prefix(b"\n").unwrap_or(rest)
            } else {
                rest
            };
        }
        self.line.extend_from_slice(chunk);
    }

    /// Interpret one line. An empty line completes the event.
    fn end_line(&mut self, mut line: &[u8]) -> Option<SseEvent> {
        if !std::mem::replace(&mut self.started, true) {
            line = line.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(line);
        }
        if line.is_empty() {
            return self.dispatch();
        }
        let line = String::from_utf8_lossy(line);
        let (field, value) = line.split_once(':').unwrap_or((&line, ""));
        let value = value.strip_prefix(' ').unwrap_or(value);
        match field {
            "event" => self.event.event = value.to_string(),
            "data" => {
                self.event.data.push_str(value);
                self.event.data.push('\n');
            }
            "id" if !value.contains('\0') => self.event.id = value.to_string(),
            "retry" if value.bytes().all(|byte| byte.is_ascii_digit()) => {
                self.event.retry = value.parse().ok().map(Duration::from_millis);
            }
            _ => {}
        }
        None
    }

    /// Finish the current event. One without data is dropped.
    fn dispatch(&mut self) -> Option<SseEvent> {
        let id = self.event.id.clone();
        let mut event = std::mem::replace(
            &mut self.event,
            SseEvent {
                id,
                ..SseEvent::default()
            },
        );
        if event.data.is_empty() {
            return None;
        }
        event.data.pop();
        if event.event.is_empty() {
            event.event = "message".to_string();
        }
        Some(event)
    }
}

/// Decode a stream of bytes into events. A transport error ends the stream.
pub fn decode<S, B, E>(bytes: S) -> impl Stream<Item = Result<SseEvent>> + Send
where
    S: Stream<Item = std::result::Result<B, E>> + Send,
    B: AsRef<[u8]> + Send,
    E: Display + Send,
{
    let state = (Some(Box::pin(bytes)), Decoder::default(), VecDeque::new());
    futures::stream::unfold(state, |(mut bytes, mut decoder, mut events)| async move {
        loop {
            if let Some(event) = events.pop_front() {
                return Some((Ok(event), (bytes, decoder, events)));
            }
            match bytes.as_mut()?.next().await? {
                Ok(chunk) => decoder.push(chunk.as_ref(), &mut events),
                Err(error) => {
                    let error = OpenAIError::streaming(error.to_string());
                    return Some((Err(error), (None, decoder, events)));
                }
            }
        }
    })
}

/// Server-sent events of a response, without pings and the closing `[DONE]`.
///
/// Some models and servers ignore `stream` and answer with plain JSON, which is an
/// error here because the caller would otherwise see an empty stream.
pub fn events(
    response: reqwest::Response,
) -> Result<impl Stream<Item = Result<SseEvent>> + Send + use<>> {
    let is_json = response
        .headers()
        .get(CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.starts_with("application/json"));
    if is_json {
        return Err(OpenAIError::streaming(
            "the API answered with plain JSON; the model may not support streaming",
        ));
    }
    let events = decode(response.bytes_stream())
        .take_while(|event| {
            std::future::ready(!matches!(event, Ok(event) if event.data.trim() == "[DONE]"))
        })
        .filter(|event| std::future::ready(!matches!(event, Ok(event) if event.event == "ping")));
    Ok(events)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Decode `input`, cut into chunks of `size` bytes
    async fn read(input: &[u8], size: usize) -> Vec<SseEvent> {
        let chunks = input.chunks(size).map(Ok::<_, OpenAIError>);
        decode(futures::stream::iter(chunks))
            .map(|event| event.expect("no transport error"))
            .collect()
            .await
    }

    fn event(event: &str, data: &str, id: &str) -> SseEvent {
        SseEvent {
            event: event.to_string(),
            data: data.to_string(),
            id: id.to_string(),
            retry: None,
        }
    }

    #[tokio::test]
    async fn reads_the_same_events_however_the_bytes_are_cut() {
        let input = "\u{feff}: comment\nid: 1\ndata: é€😀\n\nevent: named\r\ndata:a\r\ndata: b\r\n\r\ndata\r\rdata:  x\n\nevent: empty\n\nid\ndata: last\n\n";
        let expected = [
            event("message", "é€😀", "1"),
            event("named", "a\nb", "1"),
            event("message", "", "1"),
            event("message", " x", "1"),
            event("message", "last", ""),
        ];
        for size in 1..=input.len() {
            assert_eq!(read(input.as_bytes(), size).await, expected, "size {size}");
        }
    }

    #[tokio::test]
    async fn a_line_feed_cut_off_from_its_return_is_consumed_once() {
        for chunks in [
            ["data: a\r", "\n", "\n"].as_slice(),
            &["data: a\r", "", "\n", "", "\n"],
            &["data: a\r", "\n", "\r", "\n"],
            &["data: a\r", "\r"],
        ] {
            let bytes = chunks.iter().map(Ok::<_, OpenAIError>);
            let mut events = Box::pin(decode(futures::stream::iter(bytes)));
            let first = events.next().await.expect("an event").expect("no error");
            assert_eq!(first, event("message", "a", ""), "{chunks:?}");
            assert!(events.next().await.is_none(), "{chunks:?}");
        }
    }

    #[tokio::test]
    async fn a_byte_order_mark_is_skipped_only_at_the_start() {
        let events = read(
            "\u{feff}data: a\n\n\u{feff}data: b\n\ndata: c\n\n".as_bytes(),
            1,
        )
        .await;
        assert_eq!(
            events,
            [event("message", "a", ""), event("message", "c", "")]
        );
    }

    #[tokio::test]
    async fn odd_fields_are_ignored_and_unfinished_events_dropped() {
        let input =
            b"retry: 250\nid: a\0b\nother: 1\ndata: \xff\n\nretry: soon\ndata: 2\n\ndata: cut";
        let events = read(input, 7).await;
        assert_eq!(events.len(), 2);
        assert_eq!(events[0].retry, Some(Duration::from_millis(250)));
        assert_eq!(events[0].id, "");
        assert_eq!(events[0].data, "\u{fffd}");
        assert_eq!(events[1].retry, None);
    }

    #[tokio::test]
    async fn a_transport_error_ends_the_stream() {
        let chunks = [
            Ok(&b"data: 1\n\ndata: 2"[..]),
            Err("connection reset"),
            Ok(&b"\n\n"[..]),
        ];
        let events: Vec<_> = decode(futures::stream::iter(chunks)).collect().await;
        assert_eq!(events.len(), 2);
        assert!(events[0].is_ok());
        assert!(
            matches!(&events[1], Err(OpenAIError::Streaming(message)) if message == "connection reset")
        );
    }
}
