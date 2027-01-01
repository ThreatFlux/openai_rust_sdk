//! Server-sent event framing, as the HTML standard defines it

use crate::api::base::response_handlers::is_media_type;
use crate::error::{OpenAIError, Result};
use futures::{Stream, StreamExt};
use reqwest::header::CONTENT_TYPE;
use std::fmt::Display;
use std::time::Duration;

/// One server-sent event. `Debug` leaves its data out, which can hold a credential.
#[derive(Clone, Default, PartialEq, Eq)]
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

impl std::fmt::Debug for SseEvent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SseEvent")
            .field("event", &self.event)
            .field("data", &format_args!("***"))
            .field("id", &self.id)
            .field("retry", &self.retry)
            .finish()
    }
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
    /// Read `chunk` up to the end of the next event, and leave the rest of it in place
    fn read(&mut self, chunk: &mut &[u8]) -> Option<SseEvent> {
        while !chunk.is_empty() {
            if std::mem::take(&mut self.after_return) {
                *chunk = chunk.strip_prefix(b"\n").unwrap_or(chunk);
            }
            let end = chunk.iter().position(|byte| matches!(byte, b'\n' | b'\r'));
            let Some(end) = end else {
                self.line.extend_from_slice(chunk);
                *chunk = &[];
                break;
            };
            self.line.extend_from_slice(&chunk[..end]);
            self.after_return = chunk[end] == b'\r';
            *chunk = &chunk[end + 1..];

            let line = std::mem::take(&mut self.line);
            if let Some(event) = self.end_line(&line) {
                return Some(event);
            }
        }
        None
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
                // An empty or too large value keeps the delay that an earlier line set
                if let Ok(delay) = value.parse() {
                    self.event.retry = Some(Duration::from_millis(delay));
                }
            }
            _ => {}
        }
        None
    }

    /// Finish the current event. One without data is dropped. The ID stays for the next one.
    fn dispatch(&mut self) -> Option<SseEvent> {
        if self.event.data.is_empty() {
            self.event.event.clear();
            self.event.retry = None;
            return None;
        }
        let id = self.event.id.clone();
        let next = SseEvent {
            id,
            ..SseEvent::default()
        };
        let mut event = std::mem::replace(&mut self.event, next);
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
    // Each event is decoded when it is asked for, so a chunk full of events takes no more
    // memory than its bytes. The number counts the bytes of the chunk that have been read.
    let state = (
        Some(Box::pin(bytes)),
        Decoder::default(),
        None::<(B, usize)>,
    );
    futures::stream::unfold(state, |(mut bytes, mut decoder, mut chunk)| async move {
        loop {
            if let Some((chunk_bytes, read)) = &mut chunk {
                let all = chunk_bytes.as_ref();
                let mut rest = &all[*read..];
                let event = decoder.read(&mut rest);
                *read = all.len() - rest.len();
                if let Some(event) = event {
                    return Some((Ok(event), (bytes, decoder, chunk)));
                }
            }
            match bytes.as_mut()?.next().await? {
                Ok(next) => chunk = Some((next, 0)),
                Err(error) => {
                    let error = OpenAIError::streaming(error.to_string());
                    return Some((Err(error), (None, decoder, None)));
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
        .is_some_and(|value| is_media_type(value, "application/json"));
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
            "\u{feff}data: \u{feff}a\n\n\u{feff}data: b\n\ndata: c\n\n".as_bytes(),
            1,
        )
        .await;
        assert_eq!(
            events,
            [event("message", "\u{feff}a", ""), event("message", "c", "")]
        );
    }

    #[tokio::test]
    async fn an_empty_stream_has_no_events() {
        assert_eq!(read(b"", 1).await, []);
        for input in [
            &b"\xEF\xBB\xBF"[..],
            b"\n\r\n\r: comment\n\nevent: named\n\n",
            // The last event never ended.
            b"data: a\n",
        ] {
            for size in 1..=input.len() {
                assert_eq!(read(input, size).await, [], "size {size}");
            }
        }
    }

    #[tokio::test]
    async fn every_line_end_separates_lines_and_events() {
        for end in ["\n", "\r", "\r\n"] {
            let input = ["data: a", "data", "data:  b", "", "data:c", "", ""].join(end);
            let expected = [event("message", "a\n\n b", ""), event("message", "c", "")];
            for size in 1..=input.len() {
                let events = read(input.as_bytes(), size).await;
                assert_eq!(events, expected, "{end:?}, size {size}");
            }
        }
    }

    #[tokio::test]
    async fn odd_fields_are_ignored_and_unfinished_events_dropped() {
        let input =
            b"retry: 250\nid: a\0b\nother: 1\ndata: \xff\n\nretry: +5\nretry: soon\ndata: 2\n\ndata: cut";
        let events = read(input, 7).await;
        assert_eq!(events.len(), 2);
        assert_eq!(events[0].retry, Some(Duration::from_millis(250)));
        assert_eq!(events[0].id, "");
        assert_eq!(events[0].data, "\u{fffd}");
        assert_eq!(events[1].retry, None);

        for ignored in ["", "99999999999999999999", "+5", "soon"] {
            let input = format!("retry: 250\nretry:{ignored}\ndata: ok\n\n");
            let events = read(input.as_bytes(), 7).await;
            assert_eq!(events.len(), 1, "{ignored:?}");
            assert_eq!(
                events[0].retry,
                Some(Duration::from_millis(250)),
                "{ignored:?}"
            );
        }
    }

    #[tokio::test]
    async fn many_short_lines_in_one_chunk_are_read_in_one_pass() {
        for end in ["\n", "\r", "\r\n"] {
            let blank = end.repeat(1 << 20);
            let input = [&blank, "data: a", end, end, &blank, "data: b", end, end].concat();
            let events = read(input.as_bytes(), input.len()).await;
            assert_eq!(
                events,
                [event("message", "a", ""), event("message", "b", "")],
                "{end:?}"
            );
        }
    }

    #[test]
    fn events_are_read_one_at_a_time() {
        let id = "i".repeat(32 * 1024);
        let input = format!(
            "id: {id}\n\n\r\n\revent: dropped\nretry: 5\n\n{}data:\n\n",
            "data: 1\n\n".repeat(1000)
        );
        let mut decoder = Decoder::default();
        let mut rest = input.as_bytes();
        for left in (0..1000).rev() {
            let found = decoder.read(&mut rest).expect("an event");
            assert_eq!(found, event("message", "1", &id));
            assert_eq!(rest.len(), left * "data: 1\n\n".len() + "data:\n\n".len());
        }
        assert_eq!(decoder.read(&mut rest), Some(event("message", "", &id)));
        assert_eq!(decoder.read(&mut rest), None);
        assert_eq!(rest, b"");
    }

    #[test]
    fn blocks_without_data_do_not_copy_the_id() {
        let mut decoder = Decoder::default();
        assert_eq!(decoder.read(&mut &b"id: a long one\n"[..]), None);
        let id = decoder.event.id.as_ptr();
        assert_eq!(
            decoder.read(&mut &b"\n\r\revent: a\nretry: 5\n\n"[..]),
            None
        );
        assert_eq!(decoder.event.id.as_ptr(), id);
        assert_eq!(
            decoder.read(&mut &b"data: 1\n\n"[..]),
            Some(event("message", "1", "a long one"))
        );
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
