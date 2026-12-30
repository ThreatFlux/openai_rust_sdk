//! Server-sent event decoding.
//!
//! Follows the event stream format of the WHATWG HTML standard. Events may be
//! split anywhere by the transport, including inside a character or line end.

use futures::{Stream, StreamExt, stream};
use std::{
    fmt,
    str::{self, Utf8Error},
    time::Duration,
};

/// One event of a server-sent event stream.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SseEvent {
    /// Event type; `message` when the server names none.
    pub event: String,
    /// The `data` lines, joined with line feeds.
    pub data: String,
    /// Last event ID the server sent; it stays set for later events.
    pub id: String,
    /// Reconnection time sent with this event.
    pub retry: Option<Duration>,
}

/// Why a server-sent event stream ended early.
#[derive(Debug)]
pub enum SseError<E> {
    /// The stream is not valid UTF-8.
    Utf8(Utf8Error),
    /// The underlying byte stream failed.
    Transport(E),
}

impl<E: fmt::Display> fmt::Display for SseError<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Utf8(error) => write!(f, "UTF8 error: {error}"),
            Self::Transport(error) => write!(f, "Transport error: {error}"),
        }
    }
}

impl<E: fmt::Debug + fmt::Display> std::error::Error for SseError<E> {}

/// Decode a byte stream into events. The stream ends after its first error.
pub fn decode<B: AsRef<[u8]>, E>(
    source: impl Stream<Item = Result<B, E>>,
) -> impl Stream<Item = Result<SseEvent, SseError<E>>> {
    let state = Some((Box::pin(source), Decoder::default()));
    stream::unfold(state, |state| async move {
        let (mut source, mut decoder) = state?;
        loop {
            match decoder.next_event() {
                Some(Ok(event)) => return Some((Ok(event), Some((source, decoder)))),
                Some(Err(error)) => return Some((Err(SseError::Utf8(error)), None)),
                None => {}
            }
            match source.next().await {
                Some(Ok(chunk)) => decoder.push(chunk.as_ref()),
                Some(Err(error)) => return Some((Err(SseError::Transport(error)), None)),
                // An unfinished event is dropped, but a cut-off character is an error.
                None => {
                    let error = str::from_utf8(&decoder.buffer[decoder.read..]).err()?;
                    return Some((Err(SseError::Utf8(error)), None));
                }
            }
        }
    })
}

/// Splits bytes into lines and collects their fields into events.
#[derive(Default)]
struct Decoder {
    /// Received bytes. Decoded ones are removed when the next chunk arrives.
    buffer: Vec<u8>,
    /// Start of the bytes in `buffer` that are not decoded yet.
    read: usize,
    /// Start of the bytes in `buffer` not yet searched for a line end.
    scanned: usize,
    /// Whether the first line was read.
    started: bool,
    /// Whether the last line ended in CR, so that a following LF belongs to it.
    after_cr: bool,
    /// The event being collected.
    event: SseEvent,
}

impl Decoder {
    /// Append a chunk. Only this moves unread bytes, so they move at most once
    /// per chunk, however many lines it holds.
    fn push(&mut self, chunk: &[u8]) {
        self.buffer.drain(..self.read);
        self.scanned -= self.read;
        self.read = 0;
        self.buffer.extend_from_slice(chunk);
    }

    /// The next complete event in the buffer.
    fn next_event(&mut self) -> Option<Result<SseEvent, Utf8Error>> {
        loop {
            let line = match self.next_line()? {
                Ok(line) => line,
                Err(error) => return Some(Err(error)),
            };
            if !line.is_empty() {
                self.add_field(&line);
            } else if let Some(event) = self.finish_event() {
                return Some(Ok(event));
            }
        }
    }

    /// The next complete line in the buffer, without its line end.
    fn next_line(&mut self) -> Option<Result<String, Utf8Error>> {
        if self.after_cr {
            if *self.buffer.get(self.read)? == b'\n' {
                self.read += 1;
                self.scanned = self.read;
            }
            self.after_cr = false;
        }
        let rest = &self.buffer[self.scanned..];
        let Some(offset) = rest.iter().position(|byte| matches!(byte, b'\r' | b'\n')) else {
            self.scanned = self.buffer.len();
            return None;
        };
        let end = self.scanned + offset;
        self.after_cr = self.buffer[end] == b'\r';
        let line = str::from_utf8(&self.buffer[self.read..end]).map(|line| {
            // One byte order mark may precede the first line.
            let marked = if self.started {
                None
            } else {
                line.strip_prefix('\u{FEFF}')
            };
            marked.unwrap_or(line).to_string()
        });
        self.started = true;
        self.read = end + 1;
        self.scanned = self.read;
        Some(line)
    }

    /// Apply one `name: value` line. Comments and unknown names are ignored.
    fn add_field(&mut self, line: &str) {
        let (name, value) = line.split_once(':').unwrap_or((line, ""));
        let value = value.strip_prefix(' ').unwrap_or(value);
        match name {
            "event" => self.event.event = value.to_string(),
            "data" => {
                self.event.data.push_str(value);
                self.event.data.push('\n');
            }
            "id" if !value.contains('\0') => self.event.id = value.to_string(),
            "retry" if value.bytes().all(|byte| byte.is_ascii_digit()) => {
                if let Ok(milliseconds) = value.parse() {
                    self.event.retry = Some(Duration::from_millis(milliseconds));
                }
            }
            _ => {}
        }
    }

    /// End the current event at a blank line. Without data there is no event, and
    /// only the ID is kept.
    fn finish_event(&mut self) -> Option<SseEvent> {
        if self.event.data.is_empty() {
            self.event.event.clear();
            self.event.retry = None;
            return None;
        }
        let next = SseEvent {
            id: self.event.id.clone(),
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

#[cfg(test)]
mod tests {
    use super::*;

    async fn decode_all(chunks: Vec<Vec<u8>>) -> Vec<Result<SseEvent, String>> {
        decode(stream::iter(
            chunks.into_iter().map(Ok::<_, std::io::Error>),
        ))
        .map(|event| event.map_err(|error| error.to_string()))
        .collect()
        .await
    }

    /// Decode as one chunk, as one byte per chunk and split in two at every
    /// position; all must agree.
    async fn events(input: &[u8]) -> Vec<Result<SseEvent, String>> {
        let whole = decode_all(vec![input.to_vec()]).await;
        let bytes = input.iter().map(|byte| vec![*byte]).collect();
        assert_eq!(decode_all(bytes).await, whole);
        for index in 0..input.len() {
            let (first, second) = input.split_at(index);
            assert_eq!(
                decode_all(vec![first.to_vec(), second.to_vec()]).await,
                whole,
                "{index}"
            );
        }
        whole
    }

    fn message(data: &str) -> SseEvent {
        SseEvent {
            event: "message".into(),
            data: data.into(),
            ..SseEvent::default()
        }
    }

    #[tokio::test]
    async fn a_leading_byte_order_mark_is_dropped() {
        let expected = [Ok(message("first")), Ok(message("second"))];
        assert_eq!(events(b"data: first\n\ndata: second\n\n").await, expected);
        assert_eq!(
            events(b"\xEF\xBB\xBFdata: first\n\ndata: second\n\n").await,
            expected
        );
        assert_eq!(
            events(b"\xEF\xBB\xBF\n\ndata: first\n\ndata: second\n\n").await,
            expected
        );
    }

    #[tokio::test]
    async fn only_one_mark_at_the_start_is_special() {
        // A second mark is part of an unknown field name.
        let twice = events(b"\xEF\xBB\xBF\xEF\xBB\xBFdata: a\n\ndata: b\n\n").await;
        assert_eq!(twice, [Ok(message("b"))]);
        let inside = events(b"data: \xEF\xBB\xBFa\n\n\xEF\xBB\xBFdata: b\n\n").await;
        assert_eq!(inside, [Ok(message("\u{FEFF}a"))]);
    }

    #[tokio::test]
    async fn an_empty_stream_has_no_events() {
        assert_eq!(decode_all(Vec::new()).await, []);
        assert_eq!(decode_all(vec![Vec::new(), Vec::new()]).await, []);
        assert_eq!(events(b"\xEF\xBB\xBF").await, []);
        assert_eq!(events(b"\n\r\n\r: comment\n\nevent: named\n\n").await, []);
        // The last event never ended.
        assert_eq!(events(b"data: a\n").await, []);
    }

    #[tokio::test]
    async fn every_line_end_separates_lines_and_events() {
        for end in ["\n", "\r", "\r\n"] {
            let input = ["data: a", "data", "data:  b", "", "data:c", "", ""].join(end);
            let expected = [Ok(message("a\n\n b")), Ok(message("c"))];
            assert_eq!(events(input.as_bytes()).await, expected, "{end:?}");
        }
    }

    #[tokio::test]
    async fn event_metadata_follows_the_standard() {
        let input = "event: named\nid: 1\nretry: 250\ndata: \u{1F980}\n\n\
                     id: a\0b\nretry: +5\nretry: soon\ndata\n\nid\ndata: c\n\n";
        let named = SseEvent {
            event: "named".into(),
            data: "\u{1F980}".into(),
            id: "1".into(),
            retry: Some(Duration::from_millis(250)),
        };
        let empty = SseEvent {
            id: "1".into(),
            ..message("")
        };
        assert_eq!(
            events(input.as_bytes()).await,
            [Ok(named), Ok(empty), Ok(message("c"))]
        );
    }

    /// Moving the unread bytes for every line would copy terabytes here.
    #[tokio::test]
    async fn many_short_lines_in_one_chunk_are_read_in_one_pass() {
        for end in ["\n", "\r", "\r\n"] {
            let blank = end.repeat(1 << 20);
            let input = [&blank, "data: a", end, end, &blank, "data: b", end, end].concat();
            let expected = [Ok(message("a")), Ok(message("b"))];
            assert_eq!(
                decode_all(vec![input.clone().into_bytes()]).await,
                expected,
                "{end:?}"
            );
            // The first event starts in the second chunk.
            let (first, second) = input.as_bytes().split_at(blank.len() + 3);
            assert_eq!(
                decode_all(vec![first.to_vec(), second.to_vec()]).await,
                expected
            );
        }
    }

    /// Copying the ID at every blank line would take 32 GiB here.
    #[tokio::test]
    async fn blank_lines_keep_a_long_id_and_reset_the_rest() {
        let id = "i".repeat(32 << 10);
        let blank = "\n".repeat(1 << 20);
        let input = format!("id: {id}\nevent: named\nretry: 5\n{blank}data: a\n\ndata:\n\n");
        let expected = ["a", ""].map(|data| {
            Ok(SseEvent {
                id: id.clone(),
                ..message(data)
            })
        });
        assert_eq!(decode_all(vec![input.into_bytes()]).await, expected);
    }

    #[tokio::test]
    async fn an_error_ends_the_stream() {
        for input in [
            &b"data: a\n\ndata: \xFF\n\ndata: b\n\n"[..],
            b"data: a\n\ndata: \xF0\x9F",
        ] {
            let decoded = decode_all(vec![input.to_vec()]).await;
            assert!(matches!(&decoded[..], [Ok(_), Err(error)] if error.starts_with("UTF8 error")));
        }
        let source = stream::iter([Ok("data: a\n\n"), Err("reset"), Ok("data: b\n\n")]);
        let decoded: Vec<_> = decode(source).collect().await;
        assert!(matches!(
            &decoded[..],
            [Ok(_), Err(SseError::Transport("reset"))]
        ));
        assert_eq!(
            SseError::Transport("reset").to_string(),
            "Transport error: reset"
        );
    }
}
