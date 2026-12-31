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

mod common;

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

/// Send a message, and print what comes back until the response is done and its audio ended
async fn demo_conversation(session: &RealtimeSession) -> openai_rust_sdk::Result<()> {
    let mut events = session.event_stream().expect("taken once");
    send_greeting(session).await?;
    let (mut done, mut audio_ended) = (false, false);
    while !(done && audio_ended)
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
                done = true;
            }
            // The audio plays on after the response is complete.
            RealtimeServerEvent::OutputAudioBufferStopped(_)
            | RealtimeServerEvent::OutputAudioBufferCleared(_) => audio_ended = true,
            RealtimeServerEvent::Error(event) => return Err(event.error.into()),
            _ => {}
        }
    }
    if !done {
        return Err(OpenAIError::streaming(
            "the connection closed before the response was done",
        ));
    }
    if !audio_ended {
        common::print_problem("⚠️ The connection closed before the audio ended.");
    }
    Ok(())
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
    common::check_part("The conversation", demo_conversation(&session).await);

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
