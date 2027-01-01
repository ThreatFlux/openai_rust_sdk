#![allow(clippy::pedantic, clippy::nursery)]
//! # Realtime over WebRTC
//!
//! Places a call to a Realtime model over WebRTC, sends it a text message and a tone, and
//! shows the events and audio that come back. The local helpers for audio buffers and voice
//! activity detection are shown first, and need no connection.
//!
//! ```bash
//! export OPENAI_API_KEY="your-api-key-here"
//! cargo run --example realtime_audio_demo
//! ```
//!
//! On a server, a WebSocket is usually simpler: see `RealtimeApi::connect`, and the
//! `realtime_speech` example for text to speech.

use openai_rust_sdk::OpenAIError;
use openai_rust_sdk::api::realtime_audio::{
    RealtimeAudioApi, RealtimeAudioConfig, RealtimeSession, RealtimeWebRtcCodec,
    VoiceActivityDetector,
};
use openai_rust_sdk::models::realtime::{
    RealtimeClientEvent, RealtimeItem, RealtimeServerEvent, RealtimeServerVad,
    RealtimeSessionConfig, RealtimeVoice,
};
use openai_rust_sdk::models::realtime_audio::{
    AudioBuffer, RealtimeAudioModels, VoiceActivityDetectionConfig,
};
use std::time::Duration;
use tokio::sync::mpsc::Receiver;

mod common;

/// The events of a session, as `RealtimeSession::event_stream` returns them
type Events = Receiver<openai_rust_sdk::Result<RealtimeServerEvent>>;

/// How long the conversation may take
const TIME_LIMIT: Duration = Duration::from_secs(60);

/// The events that end a conversation
const RESPONSE_END: &str = "the response.done event";
const AUDIO_END: &str = "the output_audio_buffer.stopped or .cleared event";

/// 100 ms of a tone at 24 kHz
fn tone() -> AudioBuffer {
    let samples = (0..2400)
        .map(|i| (8000.0 * (i as f32 * 440.0 * std::f32::consts::TAU / 24_000.0).sin()) as i16)
        .collect();
    AudioBuffer::new(samples, 24_000, 1)
}

/// Local helpers: audio buffers and voice activity detection
fn demo_local_audio() {
    let mut detector = VoiceActivityDetector::new(VoiceActivityDetectionConfig::default(), 24_000);
    let silence = AudioBuffer::new(vec![0; 2400], 24_000, 1);
    detector.process(&silence);
    detector.process(&silence);
    for (name, audio) in [("silence", silence), ("tone", tone())] {
        let result = detector.process(&audio);
        println!(
            "{name}: {} ms, energy {:.0}, speech: {}",
            audio.duration_ms(),
            audio.rms_energy(),
            result.is_speech
        );
    }
}

/// Send some audio and a message, and ask for a response
async fn send_greeting(session: &RealtimeSession) -> openai_rust_sdk::Result<()> {
    session.send_audio(tone()).await?;
    let greeting = RealtimeItem::user_text("Hello! Can you hear me?");
    session
        .send_event(&RealtimeClientEvent::create_item(greeting))
        .await?;
    session
        .send_event(&RealtimeClientEvent::create_response())
        .await
}

/// Whether a response is done whose audio ended. Without an ID, an event counts for any response.
fn is_over(done: &[Option<String>], audio_ended: &[Option<String>]) -> bool {
    let is_same = |id: &Option<String>, other: &Option<String>| {
        id.is_none() || other.is_none() || id == other
    };
    done.iter()
        .any(|id| audio_ended.iter().any(|other| is_same(id, other)))
}

/// Print what comes back until the response is done and its audio ended
async fn follow(events: &mut Events, missing: &mut &str) -> openai_rust_sdk::Result<()> {
    // IDs of responses, if the events have them
    let mut done: Vec<Option<String>> = Vec::new();
    let mut audio_ended: Vec<Option<String>> = Vec::new();
    while !is_over(&done, &audio_ended)
        && let Some(event) = events.recv().await
    {
        match event? {
            RealtimeServerEvent::SessionCreated(event) => {
                println!("Session {}", common::show(event.session.id));
            }
            RealtimeServerEvent::ResponseOutputAudioTranscriptDone(event) => {
                println!("Model: {}", common::show(event.transcript));
            }
            RealtimeServerEvent::ResponseDone(event) => {
                let usage = event.response.usage.as_ref();
                let tokens = usage.and_then(|usage| usage.total_tokens);
                println!("Tokens: {}", common::show(tokens));
                // Without audio, none stops playing either.
                if !event.response.is_completed() {
                    let failure = event.response.failure();
                    common::print_problem(format_args!(
                        "⚠️ The response is not complete: {}",
                        common::show(failure)
                    ));
                    return Ok(());
                }
                done.push(event.response.id);
                *missing = AUDIO_END;
            }
            // The audio plays on after the response is complete.
            RealtimeServerEvent::OutputAudioBufferStopped(event)
            | RealtimeServerEvent::OutputAudioBufferCleared(event) => {
                audio_ended.push(event.response_id);
            }
            RealtimeServerEvent::Error(event) => return Err(event.error.into()),
            _ => {}
        }
    }
    if !is_over(&done, &audio_ended) {
        return Err(OpenAIError::streaming(format!(
            "the connection closed without {missing}"
        )));
    }
    Ok(())
}

/// Send a message, and follow the events for at most `limit`. An event that never comes would
/// keep the call open otherwise.
async fn demo_conversation(
    greeting: impl Future<Output = openai_rust_sdk::Result<()>>,
    events: &mut Events,
    limit: Duration,
) -> openai_rust_sdk::Result<()> {
    let mut missing = RESPONSE_END;
    let conversation = async {
        greeting.await?;
        follow(events, &mut missing).await
    };
    let result = tokio::time::timeout(limit, conversation).await;
    result.unwrap_or_else(|_| {
        let error = format!("{missing} didn't come within {} s", limit.as_secs_f32());
        Err(OpenAIError::Timeout(error))
    })
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    demo_local_audio();

    let api = RealtimeAudioApi::new_with_config(
        common::try_get_api_key()?,
        RealtimeAudioConfig {
            // The SDK encodes G.711 itself. For Opus, bring your own codec.
            codec: RealtimeWebRtcCodec::Pcmu,
            connection_timeout: Duration::from_secs(30),
            ..Default::default()
        },
    )?;
    let config = RealtimeSessionConfig::new()
        .with_model(RealtimeAudioModels::GPT_REALTIME_2_1)
        .with_instructions("You are a helpful voice assistant. Answer in one sentence.")
        .with_voice(RealtimeVoice::Marin)
        .with_turn_detection(RealtimeServerVad::new().with_silence_duration_ms(500_u32));

    // Subscribe to the audio before connecting, so that none of it is missed.
    let session = api.create_session(&config).await?;
    let mut audio = session.audio_stream().expect("G.711 is decoded");
    let listener = tokio::spawn(async move {
        let mut heard = Duration::ZERO;
        while let Some(samples) = audio.recv().await {
            heard += Duration::from_secs_f64(samples.duration_seconds());
        }
        heard
    });

    api.connect_webrtc(&session).await?;
    println!("Connected, call {}", common::show(session.call_id()));
    // The call is closed even if the conversation fails.
    let mut events = session.event_stream().expect("taken once");
    let conversation = demo_conversation(send_greeting(&session), &mut events, TIME_LIMIT);
    common::check_part("The conversation", conversation.await);

    let stats = session.get_stats();
    println!(
        "Packets sent: {}, received: {}, lost: {}",
        stats.audio_packets_sent, stats.audio_packets_received, stats.audio_packets_lost
    );
    if let Err(e) = api.close_session(&session.id).await {
        common::print_failure("Closing the call", &e);
    } else {
        // The audio ends with the call.
        println!("Heard {:.2} s of audio", listener.await?.as_secs_f64());
    }
    Ok(common::finish()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    /// What the demo says of a call that sends these events and then stays open
    async fn outcome(events: &[Value]) -> Result<(), String> {
        let (sender, mut receiver) = tokio::sync::mpsc::channel(8);
        for event in events {
            let event = RealtimeServerEvent::try_from(event.clone());
            sender.send(event).await.unwrap();
        }
        let limit = Duration::from_millis(20);
        let result = demo_conversation(async { Ok(()) }, &mut receiver, limit).await;
        drop(sender);
        result.map_err(|error| error.to_string())
    }

    #[tokio::test]
    async fn a_missing_event_ends_the_conversation() {
        let done = json!({"type": "response.done", "event_id": "e1", "response":
            {"id": "resp_1", "object": "realtime.response", "status": "completed", "output": []}});
        let ended = |kind: &str, id: Value| {
            let kind = format!("output_audio_buffer.{kind}");
            json!({"type": kind, "event_id": "e2", "response_id": id})
        };
        let stopped = || ended("stopped", json!("resp_1"));
        let other = || ended("stopped", json!("resp_2"));
        let done = || done.clone();
        for events in [
            vec![done(), stopped()],
            vec![stopped(), done()],
            vec![done(), other(), stopped()],
            vec![other(), stopped(), done()],
            vec![done(), other(), ended("cleared", json!("resp_1"))],
            vec![done(), ended("stopped", Value::Null)],
        ] {
            assert_eq!(outcome(&events).await, Ok(()), "{events:?}");
        }
        for (events, missing) in [
            (vec![], RESPONSE_END),
            (vec![stopped()], RESPONSE_END),
            (vec![done()], AUDIO_END),
            (vec![done(), other()], AUDIO_END),
            (vec![other(), done()], AUDIO_END),
        ] {
            let error = outcome(&events).await.unwrap_err();
            assert!(error.contains(missing), "{error}");
        }
    }
}
