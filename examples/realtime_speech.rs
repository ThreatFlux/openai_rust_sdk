//! Turns text into a WAV file with a Realtime model, the replacement for the models of
//! `/v1/audio/speech`, which stop on 2027-01-06.
//!
//! ```bash
//! export OPENAI_API_KEY="your-api-key"
//! cargo run --example realtime_speech -- "The library closes in ten minutes." speech.wav
//! ```

use futures::StreamExt;
use openai_rust_sdk::api::common::ApiClientConstructors;
use openai_rust_sdk::api::realtime_speech::{
    RealtimeSpeech, RealtimeSpeechEvent, RealtimeSpeechRequest, SPEECH_SAMPLE_RATE, pcm16_to_wav,
};
use openai_rust_sdk::models::realtime::RealtimeVoice;
use std::io::Write as _;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut arguments = std::env::args().skip(1);
    let text = arguments
        .next()
        .unwrap_or_else(|| "The library closes in ten minutes.".to_string());
    let path = arguments.next().unwrap_or_else(|| "speech.wav".to_string());

    let request = RealtimeSpeechRequest::new(&text)
        .with_voice(RealtimeVoice::Marin)
        .with_instructions("Calm and friendly, like an announcement in a library.");
    let speech = RealtimeSpeech::new(std::env::var("OPENAI_API_KEY")?)?;

    // `synthesize` returns the finished audio in one call. The stream lets you play it while
    // the model is still speaking.
    let mut events = speech.stream(&request).await?;
    let mut pcm = Vec::new();
    let mut transcript = String::new();
    while let Some(event) = events.next().await {
        match event? {
            RealtimeSpeechEvent::Audio(chunk) => pcm.extend(chunk),
            RealtimeSpeechEvent::Transcript(words) => {
                print!("{words}");
                std::io::stdout().flush()?;
                transcript.push_str(&words);
            }
            RealtimeSpeechEvent::Done { usage } => {
                println!();
                if let Some(tokens) = usage.and_then(|usage| usage.total_tokens) {
                    println!("{tokens} tokens");
                }
            }
            _ => {}
        }
    }
    tokio::fs::write(&path, pcm16_to_wav(&pcm, SPEECH_SAMPLE_RATE, 1)).await?;
    println!("Saved {path}");

    // A model reads the text, so check that it kept to it.
    if transcript.trim() != text.trim() {
        println!("The model reports other words than the text. Listen before you use it.");
    }
    Ok(())
}
