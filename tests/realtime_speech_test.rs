#![allow(clippy::pedantic, clippy::nursery)]
//! Text to speech through Realtime, against a scripted server

#[path = "support/ws.rs"]
mod ws;

use base64::Engine as _;
use futures::StreamExt;
use openai_rust_sdk::OpenAIError;
use openai_rust_sdk::api::common::ApiClientConstructors;
use openai_rust_sdk::api::realtime_speech::{
    RealtimeSpeech, RealtimeSpeechEvent, RealtimeSpeechRequest, pcm16_to_wav,
};
use serde_json::{Value, json};
use std::time::Duration;
use tokio_tungstenite::tungstenite::protocol::CloseFrame;

fn speech(url: &str) -> RealtimeSpeech {
    RealtimeSpeech::new_with_base_url("test-key", url).unwrap()
}

/// An event with the IDs that every part of a response has
fn part(kind: &str, delta: &str) -> Value {
    json!({"type": kind, "event_id": "e", "response_id": "resp_1", "item_id": "item_1",
        "output_index": 0, "content_index": 0, "delta": delta})
}

fn audio(bytes: &[u8]) -> Value {
    let audio = base64::engine::general_purpose::STANDARD.encode(bytes);
    part("response.output_audio.delta", &audio)
}

fn done(response: Value) -> Value {
    json!({"type": "response.done", "event_id": "e", "response": response})
}

/// Read a text from a server that answers with these events and then waits
async fn read_aloud(events: Vec<Value>) -> Result<Vec<u8>, OpenAIError> {
    let (url, _server) = ws::serve(|mut peer| async move {
        for _ in 0..3 {
            peer.receive().await;
        }
        for event in events {
            peer.send(event).await;
        }
        while peer.socket.next().await.is_some() {}
    })
    .await;
    let request = RealtimeSpeechRequest::new("Hello").with_idle_timeout(Duration::from_millis(300));
    let speech = speech(&url).synthesize(&request).await?;
    Ok(speech.pcm)
}

#[tokio::test]
async fn a_text_becomes_audio() {
    let (url, server) = ws::serve(|mut peer| async move {
        peer.send(json!({"type": "session.created", "event_id": "e",
            "session": {"type": "realtime", "id": "sess_1", "object": "realtime.session"}}))
            .await;
        let mut events = Vec::new();
        for _ in 0..3 {
            events.push(peer.receive().await);
        }
        peer.send(json!({"type": "rate_limits.updated", "event_id": "e", "rate_limits": []}))
            .await;
        peer.send(part("response.output_audio_transcript.delta", "Good "))
            .await;
        // An odd number of bytes: a chunk may end in the middle of a sample.
        peer.send(audio(&[1, 0, 2])).await;
        peer.send(part("response.output_audio_transcript.delta", "day."))
            .await;
        peer.send(audio(&[0])).await;
        peer.send(done(
            json!({"id": "resp_1", "status": "completed", "output": [],
            "usage": {"total_tokens": 30, "output_token_details": {"audio_tokens": 20}}}),
        ))
        .await;
        // The client says goodbye.
        while peer.socket.next().await.is_some() {}
        (peer.uri, peer.headers, events)
    })
    .await;

    let request = RealtimeSpeechRequest::new("Good day.")
        .with_voice("marin")
        .with_instructions("Whisper.")
        .with_speed(1.2);
    let result = speech(&url).synthesize(&request).await.unwrap();
    assert_eq!(result.pcm, [1, 0, 2, 0]);
    assert_eq!(result.transcript, "Good day.");
    assert_eq!(result.usage.as_ref().unwrap().total_tokens, Some(30));
    assert_eq!(result.to_audio_buffer().samples, [1, 2]);
    assert_eq!(result.to_wav()[44..], [1, 0, 2, 0]);

    let (uri, headers, events) = server.await.unwrap();
    assert_eq!(uri, "/v1/realtime?model=gpt-realtime-2.1-mini");
    assert_eq!(headers["authorization"], "Bearer test-key");
    let session = &events[0]["session"];
    assert_eq!(events[0]["type"], "session.update");
    assert_eq!(session["type"], "realtime");
    assert_eq!(session["output_modalities"], json!(["audio"]));
    assert_eq!(session["tool_choice"], "none");
    assert_eq!(
        session["audio"],
        json!({
            "input": {"format": {"type": "audio/pcm", "rate": 24000}, "turn_detection": null},
            "output": {"format": {"type": "audio/pcm", "rate": 24000}, "voice": "marin",
                "speed": 1.2}
        })
    );
    let instructions = session["instructions"].as_str().unwrap();
    assert!(instructions.contains("word for word"));
    assert!(instructions.ends_with("Whisper."));
    assert_eq!(
        events[1],
        json!({"type": "conversation.item.create", "item": {"type": "message", "role": "user",
            "content": [{"type": "input_text", "text": "Good day."}]}})
    );
    assert_eq!(events[2], json!({"type": "response.create"}));
}

#[tokio::test]
async fn chunks_arrive_before_the_speech_is_complete() {
    let (go_on, wait) = tokio::sync::oneshot::channel::<()>();
    let (url, _server) = ws::serve(|mut peer| async move {
        for _ in 0..3 {
            peer.receive().await;
        }
        peer.send(audio(&[1, 0])).await;
        wait.await.unwrap();
        peer.send(done(json!({"status": "completed"}))).await;
        while peer.socket.next().await.is_some() {}
    })
    .await;
    let mut events = speech(&url)
        .stream(&RealtimeSpeechRequest::new("Hello"))
        .await
        .unwrap();
    assert_eq!(
        events.next().await.unwrap().unwrap(),
        RealtimeSpeechEvent::Audio(vec![1, 0])
    );
    go_on.send(()).unwrap();
    assert_eq!(
        events.next().await.unwrap().unwrap(),
        RealtimeSpeechEvent::Done { usage: None }
    );
    assert!(events.next().await.is_none());
}

#[tokio::test]
async fn failures_are_errors() {
    let cases = [
        (
            vec![
                json!({"type": "error", "event_id": "e", "error": {"type": "invalid_request_error",
                "code": "invalid_value", "message": "Invalid voice", "param": "voice"}}),
            ],
            "Invalid voice (invalid_value)",
        ),
        (
            vec![
                audio(&[1, 0]),
                done(json!({"status": "incomplete",
                    "status_details": {"type": "incomplete", "reason": "max_output_tokens"}})),
            ],
            "incomplete: max_output_tokens",
        ),
        (
            vec![done(json!({"status": "failed",
                "status_details": {"error": {"code": "server_error", "message": "boom"}}}))],
            "failed: server_error: boom",
        ),
        (
            vec![done(json!({"status": "completed"}))],
            "returned no audio",
        ),
        (
            vec![audio(&[1, 0]), done(json!({"status": "in_progress"}))],
            "didn't say that it finished",
        ),
        (
            vec![audio(&[1, 0]), done(json!({}))],
            "didn't say that it finished",
        ),
        (vec![audio(&[1, 0])], "no Realtime event within 300ms"),
    ];
    for (events, message) in cases {
        let error = read_aloud(events).await.unwrap_err().to_string();
        assert!(error.contains(message), "{error} lacks {message}");
    }
}

#[tokio::test]
async fn a_closed_connection_is_an_error_and_does_not_hang() {
    let (url, _server) = ws::serve(|mut peer| async move {
        for _ in 0..3 {
            peer.receive().await;
        }
        peer.send(audio(&[1, 0])).await;
        let frame = CloseFrame {
            code: 1011.into(),
            reason: "going away".into(),
        };
        peer.socket.close(Some(frame)).await.unwrap();
        while peer.socket.next().await.is_some() {}
    })
    .await;
    let error = speech(&url)
        .synthesize(&RealtimeSpeechRequest::new("Hello"))
        .await
        .unwrap_err()
        .to_string();
    assert!(error.contains("code 1011: going away"), "{error}");
}

#[tokio::test]
async fn invalid_requests_never_reach_the_server() {
    let speech = speech("http://127.0.0.1:1");
    for request in [
        RealtimeSpeechRequest::new(" \n"),
        RealtimeSpeechRequest::new("Hello").with_speed(2.0),
    ] {
        assert!(matches!(
            speech.synthesize(&request).await,
            Err(OpenAIError::InvalidRequest(_))
        ));
    }
}

#[test]
fn wav_header() {
    let wav = pcm16_to_wav(&[1, 2, 3, 4], 24_000, 1);
    let field = |at: usize| u32::from_le_bytes(wav[at..at + 4].try_into().unwrap());
    assert_eq!(&wav[..4], b"RIFF");
    assert_eq!(field(4), 40);
    assert_eq!(&wav[8..16], b"WAVEfmt ");
    assert_eq!(field(16), 16);
    assert_eq!(wav[20..24], [1, 0, 1, 0]);
    assert_eq!(field(24), 24_000);
    assert_eq!(field(28), 48_000);
    assert_eq!(wav[32..36], [2, 0, 16, 0]);
    assert_eq!(&wav[36..40], b"data");
    assert_eq!(field(40), 4);
    assert_eq!(wav[44..], [1, 2, 3, 4]);
}

#[tokio::test]
async fn a_server_that_never_answers_the_handshake_runs_into_the_idle_timeout() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let speech = speech(&format!("http://{}", listener.local_addr().unwrap()));
    let request = RealtimeSpeechRequest::new("Hello").with_idle_timeout(Duration::from_millis(200));
    let result = tokio::time::timeout(Duration::from_secs(5), speech.synthesize(&request)).await;
    let error = result.expect("synthesize() hangs").unwrap_err();
    assert!(matches!(error, OpenAIError::Timeout(_)), "{error}");
}
