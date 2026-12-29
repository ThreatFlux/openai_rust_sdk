//! Byte order mark handling for server-sent event streams.

use bytes::Bytes;
use futures::{Stream, StreamExt, future, stream};

/// The UTF-8 byte order mark
const BOM: &[u8] = b"\xEF\xBB\xBF";

/// Drop UTF-8 byte order marks at the start of a stream, however the transport
/// splits them. `eventsource-stream` 0.2.3 cannot take one as its first input.
pub fn without_leading_bom<E>(
    source: impl Stream<Item = Result<Bytes, E>>,
) -> impl Stream<Item = Result<Bytes, E>> {
    // The bytes held back while they may still turn out to be a mark.
    let mut start = Some(Vec::new());
    source
        .map(Some)
        .chain(stream::iter([None]))
        .filter_map(move |item| {
            let output = match (item, start.take()) {
                (Some(Ok(chunk)), Some(mut held)) => {
                    held.extend_from_slice(&chunk);
                    while held.starts_with(BOM) {
                        held.drain(..BOM.len());
                    }
                    if BOM.starts_with(&held) {
                        start = Some(held);
                        None
                    } else {
                        Some(Ok(held.into()))
                    }
                }
                (Some(Err(error)), held) => {
                    start = held;
                    Some(Err(error))
                }
                (Some(chunk), None) => Some(chunk),
                (None, held) => held
                    .filter(|held| !held.is_empty())
                    .map(|held| Ok(held.into())),
            };
            future::ready(output)
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use eventsource_stream::Eventsource;

    async fn events(chunks: &[&'static [u8]]) -> Vec<Result<String, String>> {
        let source = stream::iter(chunks.to_vec())
            .map(|chunk| Ok::<_, std::io::Error>(Bytes::from_static(chunk)));
        without_leading_bom(source)
            .eventsource()
            .map(|event| {
                event
                    .map(|event| event.data)
                    .map_err(|error| error.to_string())
            })
            .collect()
            .await
    }

    #[tokio::test]
    async fn a_leading_mark_does_not_change_the_events() {
        let expected = [Ok("first".to_string()), Ok("second".to_string())];
        let cases: [&[&'static [u8]]; 7] = [
            &[b"data: first\n\ndata: second\n\n"],
            &[b"\xEF\xBB\xBFdata: first\n\ndata: second\n\n"],
            &[
                b"\xEF",
                b"\xBB",
                b"\xBF",
                b"data: first\n\ndata: second\n\n",
            ],
            &[b"\xEF\xBB", b"\xBFdata: first\n\n", b"data: second\n\n"],
            &[
                b"",
                b"\xEF\xBB\xBF",
                b"",
                b"data: first\n\ndata: second\n\n",
            ],
            &[
                b"\xEF\xBB\xBF\xEF",
                b"\xBB\xBFdata: first\n\ndata: second\n\n",
            ],
            &[b"d", b"ata: first\n\ndata: second\n\n"],
        ];
        for chunks in cases {
            assert_eq!(events(chunks).await, expected, "{chunks:?}");
        }
    }

    #[tokio::test]
    async fn a_mark_inside_the_stream_is_content() {
        let chunks: &[&'static [u8]] = &[b"data: a\n\n", b"data: \xEF\xBB\xBFb\n\n"];
        assert_eq!(
            events(chunks).await,
            [Ok("a".to_string()), Ok("\u{FEFF}b".to_string())]
        );
    }

    #[tokio::test]
    async fn an_empty_stream_or_a_lone_mark_has_no_events() {
        let cases: [&[&'static [u8]]; 3] = [&[], &[b""], &[b"\xEF\xBB\xBF"]];
        for chunks in cases {
            assert_eq!(events(chunks).await, [], "{chunks:?}");
        }
    }

    #[tokio::test]
    async fn a_cut_off_mark_and_transport_errors_are_reported() {
        let cut_off: &[&'static [u8]] = &[b"\xEF\xBB"];
        assert!(matches!(events(cut_off).await.as_slice(), [Err(_)]));

        let source = stream::iter([
            Ok(Bytes::from_static(b"\xEF")),
            Err("reset"),
            Ok(Bytes::from_static(b"\xBB\xBFdata")),
        ]);
        let output: Vec<_> = without_leading_bom(source).collect().await;
        assert_eq!(output, [Err("reset"), Ok(Bytes::from_static(b"data"))]);
    }
}
